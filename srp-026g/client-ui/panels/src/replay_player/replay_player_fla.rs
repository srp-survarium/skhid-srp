use super::*;

pub mod bottom_staff_1 {
    use super::*;
    pub const BOTTOM_STAFF_1: Panel = Panel {
        name: "replay_player_fla.bottom_staff_1",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btn_next_frame", Kind::Reference),
            Field("speedStepper", Kind::Reference),
            Field("btn_next_label", Kind::Reference),
            Field("btn_start", Kind::Reference),
            Field("btn_play", Kind::Reference),
            Field("btn_previous_frame", Kind::Reference),
            Field("btn_camera", Kind::Reference),
            Field("btn_end", Kind::Reference),
            Field("btn_previous_label", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("__setPropDict", Kind::Reference),
            Method(
                "__setProp_speedStepper_bottom_staff_",
                __set_prop_speed_stepper_bottom_staff_,
            ),
            Method(
                "__setProp_speedStepper_bottom_staff__1",
                set_prop_speed_stepper_bottom_staff_1,
            ),
            Method(
                "__setProp_btn_play_bottom_staff_",
                __set_prop_btn_play_bottom_staff_,
            ),
            Method(
                "__setProp_btn_play_bottom_staff__2",
                set_prop_btn_play_bottom_staff_2,
            ),
            Method(
                "__setProp_btn_start_bottom_staff_",
                __set_prop_btn_start_bottom_staff_,
            ),
            Method(
                "__setProp_btn_start_bottom_staff__3",
                set_prop_btn_start_bottom_staff_3,
            ),
            Method(
                "__setProp_btn_end_bottom_staff_",
                __set_prop_btn_end_bottom_staff_,
            ),
            Method(
                "__setProp_btn_end_bottom_staff__4",
                set_prop_btn_end_bottom_staff_4,
            ),
            Method(
                "__setProp_btn_previous_frame_bottom_staff_",
                __set_prop_btn_previous_frame_bottom_staff_,
            ),
            Method(
                "__setProp_btn_previous_frame_bottom_staff__5",
                set_prop_btn_previous_frame_bottom_staff_5,
            ),
            Method(
                "__setProp_btn_next_frame_bottom_staff_",
                __set_prop_btn_next_frame_bottom_staff_,
            ),
            Method(
                "__setProp_btn_next_frame_bottom_staff__6",
                set_prop_btn_next_frame_bottom_staff_6,
            ),
            Method(
                "__setProp_btn_previous_label_bottom_staff_",
                __set_prop_btn_previous_label_bottom_staff_,
            ),
            Method(
                "__setProp_btn_previous_label_bottom_staff__7",
                set_prop_btn_previous_label_bottom_staff_7,
            ),
            Method(
                "__setProp_btn_next_label_bottom_staff_",
                __set_prop_btn_next_label_bottom_staff_,
            ),
            Method(
                "__setProp_btn_next_label_bottom_staff__8",
                set_prop_btn_next_label_bottom_staff_8,
            ),
            Method(
                "__setProp_btn_camera_bottom_staff_",
                __set_prop_btn_camera_bottom_staff_,
            ),
            Method(
                "__setProp_btn_camera_bottom_staff__9",
                set_prop_btn_camera_bottom_staff_9,
            ),
            Method("frame1", frame1),
            Method("frame2", frame2),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_speed_stepper_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "speedStepper")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "speedStepper")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "speedStepper")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "speedStepper")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "speedStepper")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "speedStepper")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "speedStepper")?, "focusable", Flag(true))?;
            u.set(u.get(this, "speedStepper")?, "maximum", Number(10.0))?;
            u.set(u.get(this, "speedStepper")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "speedStepper")?, "stepSize", Number(1.0))?;
            u.set(u.get(this, "speedStepper")?, "value", Number(0.0))?;
            u.set(u.get(this, "speedStepper")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "speedStepper")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_speed_stepper_bottom_staff_1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "speedStepper")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "speedStepper")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "speedStepper")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "speedStepper")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "speedStepper")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "speedStepper")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "speedStepper")?, "focusable", Flag(true))?;
            u.set(u.get(this, "speedStepper")?, "maximum", Number(10.0))?;
            u.set(u.get(this, "speedStepper")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "speedStepper")?, "stepSize", Number(1.0))?;
            u.set(u.get(this, "speedStepper")?, "value", Number(0.0))?;
            u.set(u.get(this, "speedStepper")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "speedStepper")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_play_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_play")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_play")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_play")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_play")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_play")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_play")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_play")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_play")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_play")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_play")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_play")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_play_bottom_staff_2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_play")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_play")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_play")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_play")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_play")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_play")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_play")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_play")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_play")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_play")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_play")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_play")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_start_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_start")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_start")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_start")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_start")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_start")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_start")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_start")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_start")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_start")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_start")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_start")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_start_bottom_staff_3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_start")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_start")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_start")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_start")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_start")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_start")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_start")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_start")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_start")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_start")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_start")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_start")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_end_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_end")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(
                    u.at(u.get(this, "__setPropDict")?, u.get(this, "btn_end")?)?,
                ))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_end")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_end")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_end")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_end")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_end")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_end")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_end")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_end")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_end")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_end_bottom_staff_4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_end")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(
                    u.at(u.get(this, "__setPropDict")?, u.get(this, "btn_end")?)?,
                ))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_end")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_end")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_end")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_end")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_end")?, "enabled", Flag(true))?;
            u.set(u.get(this, "btn_end")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_end")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_end")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_end")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_end")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_previous_frame_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_frame")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_previous_frame")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_frame")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(
                u.get(this, "btn_previous_frame")?,
                "autoRepeat",
                Flag(false),
            )?;
            u.set(
                u.get(this, "btn_previous_frame")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "btn_previous_frame")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_previous_frame")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_previous_frame")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_previous_frame")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_previous_frame")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_previous_frame")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_previous_frame")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_previous_frame")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_previous_frame_bottom_staff_5(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_frame")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_previous_frame")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_frame")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(
                u.get(this, "btn_previous_frame")?,
                "autoRepeat",
                Flag(false),
            )?;
            u.set(
                u.get(this, "btn_previous_frame")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "btn_previous_frame")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_previous_frame")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_previous_frame")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_previous_frame")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_previous_frame")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_previous_frame")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_previous_frame")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_previous_frame")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_next_frame_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_frame")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_next_frame")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_frame")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_next_frame")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_next_frame")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_next_frame")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_next_frame")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_next_frame")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_next_frame")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_next_frame")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_next_frame_bottom_staff_6(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_frame")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_next_frame")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_frame")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_next_frame")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_next_frame")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_next_frame")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_next_frame")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_next_frame")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_next_frame")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_next_frame")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_next_frame")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_frame")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_previous_label_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_label")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_previous_label")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_label")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(
                u.get(this, "btn_previous_label")?,
                "autoRepeat",
                Flag(false),
            )?;
            u.set(
                u.get(this, "btn_previous_label")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "btn_previous_label")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_previous_label")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_previous_label")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_previous_label")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_previous_label")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_previous_label")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_previous_label")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_previous_label")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_previous_label_bottom_staff_7(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_label")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_previous_label")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_previous_label")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(
                u.get(this, "btn_previous_label")?,
                "autoRepeat",
                Flag(false),
            )?;
            u.set(
                u.get(this, "btn_previous_label")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "btn_previous_label")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_previous_label")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_previous_label")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_previous_label")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_previous_label")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_previous_label")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_previous_label")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_previous_label")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_previous_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_next_label_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_label")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_next_label")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_label")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_next_label")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_next_label")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_next_label")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_next_label")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_next_label")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_next_label")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_next_label")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_next_label_bottom_staff_8(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_label")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_next_label")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_next_label")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_next_label")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_next_label")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_next_label")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_next_label")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_next_label")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_next_label")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_next_label")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_next_label")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_next_label")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn __set_prop_btn_camera_bottom_staff_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_camera")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_camera")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_camera")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_camera")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_camera")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_camera")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_camera")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_camera")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_camera")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_camera")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_camera")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_camera")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn set_prop_btn_camera_bottom_staff_9(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "btn_camera")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "btn_camera")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "btn_camera")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_camera")?,
                    u.text("componentInspectorSetting"),
                    Flag(true),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            u.set(u.get(this, "btn_camera")?, "autoRepeat", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "btn_camera")?, "data", u.text(""))?;
            u.set(u.get(this, "btn_camera")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_camera")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "btn_camera")?, "focusable", Flag(true))?;
            u.set(u.get(this, "btn_camera")?, "label", u.text(""))?;
            u.set(u.get(this, "btn_camera")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "toggle", Flag(false))?;
            u.set(u.get(this, "btn_camera")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "btn_camera")?,
                    u.text("componentInspectorSetting"),
                    Flag(false),
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "__setProp_btn_camera_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_next_label_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_previous_label_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_next_frame_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_previous_frame_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_end_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_start_bottom_staff_", &[])?;
        u.send(this, "__setProp_btn_play_bottom_staff_", &[])?;
        u.send(this, "__setProp_speedStepper_bottom_staff_", &[])?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "__setProp_btn_camera_bottom_staff__9", &[])?;
        u.send(this, "__setProp_btn_next_label_bottom_staff__8", &[])?;
        u.send(this, "__setProp_btn_previous_label_bottom_staff__7", &[])?;
        u.send(this, "__setProp_btn_next_frame_bottom_staff__6", &[])?;
        u.send(this, "__setProp_btn_previous_frame_bottom_staff__5", &[])?;
        u.send(this, "__setProp_btn_end_bottom_staff__4", &[])?;
        u.send(this, "__setProp_btn_start_bottom_staff__3", &[])?;
        u.send(this, "__setProp_btn_play_bottom_staff__2", &[])?;
        u.send(this, "__setProp_speedStepper_bottom_staff__1", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "__setPropDict",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(1.0),
                u.get(this, "frame2")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "replay_player_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("SEEK_KEY_MS", Kind::Int),
            Field("SEEK_TICK_MS", Kind::Int),
        ],
        instance: &[
            Field("playersBar", Kind::Reference),
            Field("freeViewButton", Kind::Reference),
            Field("labelsBar", Kind::Reference),
            Field("bottomPanel", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("btn_start", Kind::Reference),
            Field("btn_end", Kind::Reference),
            Field("btn_play", Kind::Reference),
            Field("stepper", Kind::Reference),
            Field("btn_previous_label", Kind::Reference),
            Field("btn_previous_frame", Kind::Reference),
            Field("btn_next_label", Kind::Reference),
            Field("btn_next_frame", Kind::Reference),
            Field("btn_camera", Kind::Reference),
            Field("_ignoreEvent", Kind::Boolean),
            Field("offset", Kind::Int),
            Field("optionsContainer", Kind::Reference),
            Field("layout", Kind::Reference),
            Field("scaleFactor", Kind::Number),
            Field("temp_data", Kind::Reference),
            Field("temp_players", Kind::Reference),
            Field("i", Kind::Uint),
            Field("temp_options", Kind::Reference),
            Field("inDrag", Kind::Boolean),
            Field("freeView", Kind::Boolean),
            Field("followed", Kind::Reference),
            Field("placesIn", Kind::Reference),
            Field("markerStarts", Kind::Reference),
            Method("set_camera_smooth", set_camera_smooth),
            Method("onCameraChange", on_camera_change),
            Method("onFreeViewClicked", on_free_view_clicked),
            Method("onPlayerClikedClicked", on_player_cliked_clicked),
            Method("onEventRender", on_event_render),
            Method("onStageResize", on_stage_resize),
            Method("onStepperUpdate", on_stepper_update),
            Method("onPlayClicked", on_play_clicked),
            Method("onLabelChange", on_label_change),
            Method("onFrameChange", on_frame_change),
            Method("srp_key", srp_key),
            Method("srp_places", srp_places),
            Method("onMoveClicked", on_move_clicked),
            Method("onSliderUpdate", on_slider_update),
            Method("setData", set_data),
            Method("updateSpeedStepper", update_speed_stepper),
            Method("roundValue", round_value),
            Method("setPosition", set_position),
            Method("selectActiveLabel", select_active_label),
            Method("updateActiveLabel", update_active_label),
            Method("checkFrameButtons", check_frame_buttons),
            Method("setButtonEnabled", set_button_enabled),
            Method("checkLabelButtons", check_label_buttons),
            Method("setActiveLabel", set_active_label),
            Method("beginDrag", begin_drag),
            Method("onEndDrag", on_end_drag),
            Method("updateTest", update_test),
            Method("updatePos", update_pos),
            Method("set_match_time", set_match_time),
            Method("set_play_state", set_play_state),
            Method("set_active_label", set_active_label_2),
            Method("set_data", set_data_2),
            Method("set_position", set_position_2),
            Method("show_buttons", show_buttons),
            Method("set_markers_list", set_markers_list),
            Method("set_players_list", set_players_list),
            Method("show_scene_options", show_scene_options),
            Method("onSliderCheckBoxClick", on_slider_check_box_click),
            Method("onSliderUpdateOptions", on_slider_update_options),
            Method("set_scene_settings", set_scene_settings),
            Method("__setProp_labelsBar_", __set_prop_labels_bar_),
            Method("__setProp_playersBar_", __set_prop_players_bar_),
            Method("__setProp_freeViewButton_", __set_prop_free_view_button_),
            Method("frame1", frame1),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_camera_smooth(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "btn_camera")?, "selected", value)?;
        Ok(Undefined)
    }

    fn on_camera_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("camera_smooth_changed"),
                u.path(this, &["btn_camera", "selected"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_free_view_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "playersBar")?, "selectedIndex", Number(-1.0))?;
        u.set(this, "freeView", Flag(true))?;
        u.set(this, "followed", Null)?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("select_free_view")],
        )?;
        Ok(Undefined)
    }

    fn on_player_cliked_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut place: Value;
        if u.truth(u.get(this, "_ignoreEvent")?) {
            u.set(this, "_ignoreEvent", Flag(false))?;
            return Ok(Undefined);
        }
        let inner_button = Flag(u.is(
            u.path(e, &["target", "parent"])?,
            u.class("scaleform.clik.controls.Button")?,
        ));
        let button_renderer = if u.is(
            u.path(e, &["target", "parent"])?,
            u.class("scaleform.clik.controls.Button")?,
        ) {
            u.cast(
                u.path(e, &["target", "parent"])?,
                u.class("scaleform.clik.controls.Button")?,
            )
        } else {
            u.cast(
                u.get(e, "target")?,
                u.class("scaleform.clik.controls.Button")?,
            )
        };
        if u.truth(button_renderer) {
            u.set(this, "freeView", Flag(false))?;
            u.set(
                this,
                "followed",
                u.record(&[
                    ("ids", u.path(button_renderer, &["data", "ids"])?),
                    (
                        "view",
                        if u.truth(inner_button) {
                            if u.equals(u.path(e, &["target", "name"])?, u.text("btnFirstView")) {
                                Number(0.0)
                            } else {
                                Number(1.0)
                            }
                        } else {
                            Number(0.0)
                        },
                    ),
                ]),
            )?;
            {
                let iteration_values = u.path(this, &["followed", "ids"])?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    place = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                    u.send(
                        u.class("ExternalInterface")?,
                        "call",
                        &[
                            u.text("select_player"),
                            place,
                            u.path(this, &["followed", "view"])?,
                        ],
                    )?;
                }
            }
        }
        if u.truth(inner_button) {
            u.set(this, "_ignoreEvent", Flag(true))?;
        }
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onEventRender")?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_event_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ignoreEvent", Flag(false))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onEventRender")?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(u.path(this, &["stage", "stageWidth"])?));
        let h = Number(u.number(u.path(this, &["stage", "stageHeight"])?));
        let mut factor = Number(u.number(
            if u.compare(
                Number((u.number(w)) / (u.number(h))),
                Number(1.85),
                Comparison::Less,
            ) {
                Number((u.number(w)) / (1920.0))
            } else {
                Number((u.number(h)) / (1080.0))
            },
        ));
        if !(u.compare(factor, Number(1.0), Comparison::Greater)) {
            factor = Number(1.0);
        }
        u.set(this, "scaleFactor", factor)?;
        u.set(this, "scaleX", u.set(this, "scaleY", factor)?)?;
        u.send(u.get(this, "layout")?, "setScaleFactor", &[factor])?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        u.set(
            u.get(this, "freeViewButton")?,
            "x",
            Number(
                (((u.number(u.path(this, &["stage", "stageWidth"])?))
                    / (u.number(u.get(this, "scaleFactor")?)))
                    - (u.number(u.path(this, &["freeViewButton", "width"])?)))
                    - (10.0),
            ),
        )?;
        u.set(
            u.get(this, "freeViewButton")?,
            "y",
            u.add(&[
                u.path(this, &["playersBar", "y"])?,
                u.path(this, &["playersBar", "height"])?,
                Number(4.0),
            ]),
        )?;
        Ok(Undefined)
    }

    fn on_stepper_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let value = Number(u.number(u.path(this, &["stepper", "value"])?));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("update_play_speed"), value],
        )?;
        u.send(this, "updateSpeedStepper", &[])?;
        Ok(Undefined)
    }

    fn on_play_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("button_play_clicked"),
                Flag(!(u.truth(u.path(this, &["btn_play", "selected"])?))),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_label_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        {
            let target_obj = u.get(this, "labelsBar")?;
            u.set(
                target_obj,
                "selectedIndex",
                u.plus(
                    u.get(target_obj, "selectedIndex")?,
                    if u.equals(u.get(e, "target")?, u.get(this, "btn_previous_label")?) {
                        Number(-1.0)
                    } else {
                        Number(1.0)
                    },
                ),
            )?
        };
        Ok(Undefined)
    }

    fn on_frame_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        {
            let target_obj = u.get(this, "slider")?;
            u.set(
                target_obj,
                "value",
                u.plus(
                    u.get(target_obj, "value")?,
                    if u.equals(u.get(e, "target")?, u.get(this, "btn_previous_frame")?) {
                        Number(-1.0)
                    } else {
                        Number(1.0)
                    },
                ),
            )?
        };
        Ok(Undefined)
    }

    fn srp_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let mut step = Number(0.0);
        'choice1: {
            let case_value = name;
            let choice = if case_value == u.text("followed") {
                0
            } else if case_value == u.text("free_view") {
                1
            } else if case_value == u.text("another") {
                2
            } else if case_value == u.text("pause") {
                3
            } else if case_value == u.text("back") {
                4
            } else if case_value == u.text("forward") {
                5
            } else if case_value == u.text("strafe_back") {
                6
            } else if case_value == u.text("strafe_forward") {
                7
            } else if case_value == u.text("tick_back") {
                8
            } else if case_value == u.text("tick_forward") {
                9
            } else {
                10
            };
            if choice == 0 {
                u.set(this, "freeView", Flag(false))?;
                return Ok(Undefined);
            }
            if choice <= 1 {
                u.set(this, "freeView", Flag(true))?;
                return Ok(Undefined);
            }
            if choice <= 2 {
                u.set(this, "followed", Null)?;
                return Ok(Undefined);
            }
            if choice <= 3 {
                u.set(
                    u.get(this, "btn_play")?,
                    "selected",
                    Flag(!(u.truth(u.path(this, &["btn_play", "selected"])?))),
                )?;
                u.send(this, "onPlayClicked", &[Null])?;
                return Ok(Undefined);
            }
            if choice <= 4 {
                step = Number(f64::from(u.int(Number(
                    -(u.number(u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_KEY_MS")?)),
                ))));
                break 'choice1;
            }
            if choice <= 5 {
                step = Number(f64::from(u.int(
                    u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_KEY_MS")?,
                )));
                break 'choice1;
            }
            if choice <= 6 {
                step = Number(f64::from(u.int(if u.truth(u.get(this, "freeView")?) {
                    Number(0.0)
                } else {
                    Number(
                        -(u.number(
                            u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_KEY_MS")?,
                        )),
                    )
                })));
                break 'choice1;
            }
            if choice <= 7 {
                step = Number(f64::from(u.int(if u.truth(u.get(this, "freeView")?) {
                    Number(0.0)
                } else {
                    u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_KEY_MS")?
                })));
                break 'choice1;
            }
            if choice <= 8 {
                step = Number(f64::from(u.int(Number(
                    -(u.number(u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_TICK_MS")?)),
                ))));
                break 'choice1;
            }
            if choice <= 9 {
                step = Number(f64::from(u.int(
                    u.get(u.class("replay_player_fla.MainTimeline")?, "SEEK_TICK_MS")?,
                )));
                break 'choice1;
            }
        }
        let to = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.path(this, &["slider", "minimum"])?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        u.path(this, &["slider", "maximum"])?,
                        u.plus(u.path(this, &["slider", "position"])?, step),
                    ],
                )?,
            ],
        )?));
        if (!u.equals(step, Number(0.0))) && (!u.equals(to, u.path(this, &["slider", "position"])?))
        {
            u.set(u.get(this, "slider")?, "value", to)?;
        }
        Ok(Undefined)
    }

    fn srp_places(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = u.list(args.get(0..).unwrap_or_default());

        let mut place: Value;
        let before = u.get(this, "placesIn")?;
        u.set(this, "placesIn", places)?;
        if (!(u.truth(u.get(this, "followed")?))) || (u.truth(u.get(this, "freeView")?)) {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.path(this, &["followed", "ids"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                place = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                if (u.truth(u.at(places, place)?)) && (!(u.truth(u.at(before, place)?))) {
                    u.send(
                        u.class("ExternalInterface")?,
                        "call",
                        &[
                            u.text("select_player"),
                            place,
                            u.path(this, &["followed", "view"])?,
                        ],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn on_move_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(
            u.get(this, "slider")?,
            "value",
            if u.equals(u.get(e, "target")?, u.get(this, "btn_start")?) {
                u.path(this, &["slider", "minimum"])?
            } else {
                u.path(this, &["slider", "maximum"])?
            },
        )?;
        Ok(Undefined)
    }

    fn on_slider_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let value = Number(f64::from(
            u.int(u.path(this, &["slider", "position"])?) as u32
        ));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("update_position"), value],
        )?;
        u.send(this, "checkFrameButtons", &[])?;
        u.send(this, "selectActiveLabel", &[])?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(u.get(this, "slider")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "slider")?, "snapInterval", Number(1.0))?;
        if !u.get(value, "match_time")?.missing() {
            u.send(this, "set_match_time", &[u.get(value, "match_time")?])?;
        }
        u.send(this, "setPosition", &[Number(0.0)])?;
        u.set(u.get(this, "stepper")?, "stepSize", Number(0.1))?;
        u.set(u.get(this, "stepper")?, "minimum", Number(0.01))?;
        u.set(u.get(this, "stepper")?, "maximum", Number(10.0))?;
        u.set(u.get(this, "stepper")?, "value", Number(1.0))?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        Ok(Undefined)
    }

    fn update_speed_stepper(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.path(this, &["stepper", "value"])?,
            Number(0.1),
            Comparison::LessEqual,
        ) {
            if !u.equals(u.path(this, &["stepper", "stepSize"])?, Number(0.01)) {
                u.set(u.get(this, "stepper")?, "stepSize", Number(0.01))?;
            }
        } else if !u.equals(u.path(this, &["stepper", "stepSize"])?, Number(0.1)) {
            u.set(u.get(this, "stepper")?, "stepSize", Number(0.1))?;
        }
        Ok(Undefined)
    }

    fn round_value(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let new_value = Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number((u.number(value)) / (0.01))],
            )?)) * (0.01),
        );
        Ok(Number(u.number(new_value)))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(u.get(this, "slider")?, "setPlaybackValue", &[value])?;
        u.send(this, "selectActiveLabel", &[])?;
        u.send(this, "checkFrameButtons", &[])?;
        Ok(Undefined)
    }

    fn select_active_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let refresh = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));

        let mut middle: Value;

        let labels = u.cast(
            u.path(this, &["labelsBar", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let position = Number(u.number(u.path(this, &["slider", "position"])?));
        let mut low = Number(0.0);
        let mut high = Number(f64::from(u.int(u.path(this, &["markerStarts", "length"])?)));

        while u.compare(low, high, Comparison::Less) {
            u.iteration()?;
            middle = Number(f64::from(u.int(Number(f64::from(
                (u.int(u.plus(low, high)) as u32).wrapping_shr(1_i32 as u32),
            )))));
            if u.compare(
                u.get(
                    u.at(labels, u.at(u.get(this, "markerStarts")?, middle)?)?,
                    "time",
                )?,
                position,
                Comparison::LessEqual,
            ) {
                low = Number(f64::from(u.int(u.plus(middle, Number(1.0)))));
            } else {
                high = Number(f64::from(u.int(middle)));
            }
        }
        let selected = Number(f64::from(u.int(if u.equals(low, Number(0.0)) {
            Number(-1.0)
        } else {
            u.at(
                u.get(this, "markerStarts")?,
                Number((u.number(low)) - (1.0)),
            )?
        })));
        if (u.truth(refresh))
            || (!u.equals(u.path(this, &["labelsBar", "selectedIndex"])?, selected))
        {
            u.send(this, "setActiveLabel", &[selected])?;
        }
        Ok(Undefined)
    }

    fn update_active_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let active_label = Number(f64::from(
            u.int(u.path(this, &["labelsBar", "selectedIndex"])?) as u32,
        ));
        u.set(
            u.get(this, "slider")?,
            "value",
            u.get(
                u.at(u.path(this, &["labelsBar", "dataProvider"])?, active_label)?,
                "time",
            )?,
        )?;
        u.send(this, "checkLabelButtons", &[])?;
        Ok(Undefined)
    }

    fn check_frame_buttons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let position = Number(u.number(u.path(this, &["slider", "position"])?));
        u.send(
            this,
            "setButtonEnabled",
            &[
                u.get(this, "btn_start")?,
                Flag(!u.equals(position, Number(0.0))),
            ],
        )?;
        u.send(
            this,
            "setButtonEnabled",
            &[
                u.get(this, "btn_previous_frame")?,
                Flag(!u.equals(position, Number(0.0))),
            ],
        )?;
        u.send(
            this,
            "setButtonEnabled",
            &[
                u.get(this, "btn_end")?,
                Flag(!u.equals(position, u.path(this, &["slider", "maximum"])?)),
            ],
        )?;
        u.send(
            this,
            "setButtonEnabled",
            &[
                u.get(this, "btn_next_frame")?,
                Flag(!u.equals(position, u.path(this, &["slider", "maximum"])?)),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_button_enabled(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        let value = Flag(u.truth(Value::arg(args, 1)));
        if !u.equals(u.get(button, "enabled")?, value) {
            u.set(button, "enabled", value)?;
        }
        Ok(Undefined)
    }

    fn check_label_buttons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let count = Number(f64::from(u.int(
            if u.path(this, &["labelsBar", "dataProvider"])?.missing() {
                Number(0.0)
            } else {
                u.path(this, &["labelsBar", "dataProvider", "length"])?
            },
        )));
        u.send(
            this,
            "setButtonEnabled",
            &[u.get(this, "btn_previous_label")?, {
                let test = Flag(u.compare(count, Number(0.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["labelsBar", "selectedIndex"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                }
            }],
        )?;
        u.send(
            this,
            "setButtonEnabled",
            &[u.get(this, "btn_next_label")?, {
                let test = Flag(u.compare(count, Number(0.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(
                        u.path(this, &["labelsBar", "selectedIndex"])?,
                        Number((u.number(count)) - (1.0)),
                    ))
                }
            }],
        )?;
        Ok(Undefined)
    }

    fn set_active_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            u.get(this, "labelsBar")?,
            "removeEventListener",
            &[u.text("clikIndexChange"), u.get(this, "updateActiveLabel")?],
        )?;
        u.set(u.get(this, "labelsBar")?, "selectedIndex", value)?;
        u.send(u.get(this, "labelsBar")?, "validateNow", &[])?;
        u.send(this, "checkLabelButtons", &[])?;
        u.send(
            u.get(this, "labelsBar")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "updateActiveLabel")?],
        )?;
        Ok(Undefined)
    }

    fn begin_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "inDrag", Flag(true))?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onEndDrag")?],
        )?;
        Ok(Undefined)
    }

    fn on_end_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "inDrag", Flag(false))?;
        u.send(
            u.get(this, "slider")?,
            "removeEventListener",
            &[u.text("valueChange"), u.get(this, "onEndDrag")?],
        )?;
        Ok(Undefined)
    }

    fn update_test(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if !u.equals(u.get(e, "target")?, u.get(this, "stage")?) {
            return Ok(Undefined);
        }
        let show_btns =
            Flag(u.equals(u.path(this, &["bottomPanel", "currentFrame"])?, Number(2.0)));
        u.send(this, "show_buttons", &[show_btns])?;
        u.send(this, "set_players_list", &[u.get(this, "temp_players")?])?;
        Ok(Undefined)
    }

    fn update_pos(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "set_position",
            &[u.plus(u.path(this, &["slider", "position"])?, Number(1.0))],
        )?;
        if u.compare(
            u.path(this, &["slider", "position"])?,
            Number(100.0),
            Comparison::Greater,
        ) {
            u.send(this, "set_play_state", &[Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn set_match_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(u.get(this, "slider")?, "maximum", value)?;
        u.send(u.get(this, "slider")?, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_play_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "btn_play")?, "selected", value)?;
        Ok(Undefined)
    }

    fn set_active_label_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(this, "setActiveLabel", &[value])?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(this, "setData", &[value])?;
        Ok(Undefined)
    }

    fn set_position_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.truth(u.get(this, "inDrag")?) {
            return Ok(Undefined);
        }
        u.send(this, "setPosition", &[value])?;
        Ok(Undefined)
    }

    fn show_buttons(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.send(
            u.get(this, "bottomPanel")?,
            "gotoAndStop",
            &[if u.truth(value) {
                Number(1.0)
            } else {
                Number(2.0)
            }],
        )?;
        u.send(this, "checkLabelButtons", &[])?;
        u.send(this, "checkFrameButtons", &[])?;
        u.set(
            u.path(this, &["bottomPanel", "layoutData"])?,
            "offsetV",
            if u.truth(value) {
                Number(-10.0)
            } else {
                Number(25.0)
            },
        )?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        Ok(Undefined)
    }

    fn set_markers_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut time: Value;
        let labels = value;
        u.set(u.get(this, "markerStarts")?, "length", Number(0.0))?;
        let mut earliest = Number(u.number(u.get(u.class("Number")?, "POSITIVE_INFINITY")?));
        let mut i = Number(f64::from(
            u.int(Number((u.number(u.get(labels, "length")?)) - (1.0))),
        ));
        while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            time = Number(u.number(u.get(u.at(labels, i)?, "time")?));
            if u.compare(time, earliest, Comparison::Less) {
                u.send(u.get(this, "markerStarts")?, "push", &[i])?;
                earliest = Number(u.number(time));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.send(u.get(this, "markerStarts")?, "reverse", &[])?;
        u.set(
            u.get(this, "labelsBar")?,
            "height",
            u.plus(
                Number((25.0) * (u.number(u.get(labels, "length")?))),
                Number(2.0),
            ),
        )?;
        u.set(
            u.get(this, "labelsBar")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[labels])?,
        )?;
        u.set(
            u.get(this, "labelsBar")?,
            "visible",
            Flag(u.compare(u.get(labels, "length")?, Number(0.0), Comparison::Greater)),
        )?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        u.send(this, "selectActiveLabel", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn set_players_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut player: Value;
        let mut key: Value;
        if !(u.truth(value)) {
            u.set(
                u.get(this, "freeViewButton")?,
                "label",
                u.text("no_players_list"),
            )?;
            return Ok(Undefined);
        }
        let players = u.list(&[]);
        let rows = u.record(&[]);
        {
            let iteration_values = value;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                player = u.at(iteration_values, key_of)?;
                key = u.coerce(
                    u.add(&[u.get(player, "team")?, u.text("/"), u.get(player, "name")?]),
                    Kind::String,
                );
                if u.at(rows, key)?.missing() {
                    u.put(rows, key, player)?;
                    u.set(player, "ids", u.list(&[]))?;
                    u.send(players, "push", &[player])?;
                }
                u.send(
                    u.get(u.at(rows, key)?, "ids")?,
                    "push",
                    &[Number(f64::from(u.int(u.get(player, "id")?) as u32))],
                )?;
            }
        }
        u.send(players, "sortOn", &[u.text("team")])?;
        u.set(
            u.get(this, "playersBar")?,
            "height",
            u.plus(
                Number((25.0) * (u.number(u.get(players, "length")?))),
                Number(2.0),
            ),
        )?;
        u.set(
            u.get(this, "playersBar")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[players])?,
        )?;
        u.set(
            u.get(this, "playersBar")?,
            "visible",
            Flag(u.compare(u.get(players, "length")?, Number(0.0), Comparison::Greater)),
        )?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        u.set(
            u.get(this, "freeViewButton")?,
            "x",
            Number(
                (((u.number(u.path(this, &["stage", "stageWidth"])?))
                    / (u.number(u.get(this, "scaleFactor")?)))
                    - (u.number(u.path(this, &["freeViewButton", "width"])?)))
                    - (10.0),
            ),
        )?;
        u.set(
            u.get(this, "freeViewButton")?,
            "y",
            Number(
                (u.number(u.plus(
                    u.path(this, &["playersBar", "y"])?,
                    Number((25.0) * (u.number(u.get(players, "length")?))),
                ))) - (30.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn show_scene_options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "optionsContainer")?, "visible", value)?;
        Ok(Undefined)
    }

    fn on_slider_check_box_click(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.path(value, &["target", "name"])?, u.text("checkBox")) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("scene_setting_checked"),
                    Number(f64::from(
                        u.int(u.path(value, &["currentTarget", "id"])?) as u32
                    )),
                    Flag(u.truth(u.path(value, &["target", "selected"])?)),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_slider_update_options(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("scene_setting_updated"),
                Number(f64::from(
                    u.int(u.path(value, &["currentTarget", "id"])?) as u32
                )),
                Number(u.number(u.path(value, &["target", "value"])?)),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_scene_settings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut slider: Value;
        if u.truth(u.path(this, &["optionsContainer", "numChildren"])?) {
            while u.truth(u.path(this, &["optionsContainer", "numChildren"])?) {
                u.iteration()?;
                u.send(
                    u.get(this, "optionsContainer")?,
                    "removeChildAt",
                    &[Number(0.0)],
                )?;
            }
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            slider = u.construct(u.class("SrvOptionSlider")?, &[])?;
            u.set(
                slider,
                "y",
                Number((u.number(i)) * (u.number(u.plus(u.get(slider, "height")?, Number(1.0))))),
            )?;
            if u.get(u.at(value, i)?, "snapInterval")?.missing() {
                u.set(u.at(value, i)?, "snapInterval", Number(0.01))?;
            }
            u.set(slider, "id", u.get(u.at(value, i)?, "id")?)?;
            u.send(
                slider,
                "addEventListener",
                &[
                    u.text("clikIndexChange"),
                    u.get(this, "onSliderUpdateOptions")?,
                ],
            )?;
            u.send(
                slider,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onSliderCheckBoxClick")?],
            )?;
            u.set(slider, "label", u.get(u.at(value, i)?, "label")?)?;
            u.set(slider, "dataProvider", u.at(value, i)?)?;
            u.set(slider, "editable", Flag(true))?;
            u.set(
                u.get(slider, "slider")?,
                "value",
                u.get(u.at(value, i)?, "value")?,
            )?;
            u.set(
                u.get(slider, "checkBox")?,
                "visible",
                u.get(u.at(value, i)?, "show_checkbox")?,
            )?;
            u.send(u.get(this, "optionsContainer")?, "addChild", &[slider])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        Ok(Undefined)
    }

    fn __set_prop_labels_bar_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "labelsBar")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "labelsBar")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "labelsBar")?, "buttonWidth", Number(60.0))?;
        u.set(u.get(this, "labelsBar")?, "direction", u.text("vertical"))?;
        u.set(u.get(this, "labelsBar")?, "enabled", Flag(true))?;
        u.set(u.get(this, "labelsBar")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "labelsBar")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "labelsBar")?,
            "itemRendererName",
            u.text("SvButton6"),
        )?;
        u.set(u.get(this, "labelsBar")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "labelsBar")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "labelsBar")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn __set_prop_players_bar_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "playersBar")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "playersBar")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "playersBar")?, "buttonWidth", Number(120.0))?;
        u.set(u.get(this, "playersBar")?, "direction", u.text("vertical"))?;
        u.set(u.get(this, "playersBar")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "playersBar")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "playersBar")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "playersBar")?,
            "itemRendererName",
            u.text("SvButtonPlayerRenderer"),
        )?;
        u.set(u.get(this, "playersBar")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "playersBar")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "playersBar")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn __set_prop_free_view_button_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "freeViewButton")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "freeViewButton")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "freeViewButton")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "freeViewButton")?, "data", u.text(""))?;
        u.set(u.get(this, "freeViewButton")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "freeViewButton")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "freeViewButton")?, "focusable", Flag(true))?;
        u.set(u.get(this, "freeViewButton")?, "label", u.text("free view"))?;
        u.set(u.get(this, "freeViewButton")?, "selected", Flag(false))?;
        u.set(u.get(this, "freeViewButton")?, "toggle", Flag(false))?;
        u.set(u.get(this, "freeViewButton")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "freeViewButton")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "labelsBar")?, "height", Number(1.0))?;
        u.set(u.get(this, "labelsBar")?, "visible", Flag(false))?;
        u.set(this, "slider", u.path(this, &["bottomPanel", "slider"])?)?;
        u.set(
            this,
            "btn_start",
            u.path(this, &["bottomPanel", "btn_start"])?,
        )?;
        u.set(this, "btn_end", u.path(this, &["bottomPanel", "btn_end"])?)?;
        u.set(
            this,
            "btn_play",
            u.path(this, &["bottomPanel", "btn_play"])?,
        )?;
        u.set(
            this,
            "stepper",
            u.path(this, &["bottomPanel", "speedStepper"])?,
        )?;
        u.set(
            this,
            "btn_previous_label",
            u.path(this, &["bottomPanel", "btn_previous_label"])?,
        )?;
        u.set(
            this,
            "btn_previous_frame",
            u.path(this, &["bottomPanel", "btn_previous_frame"])?,
        )?;
        u.set(
            this,
            "btn_next_label",
            u.path(this, &["bottomPanel", "btn_next_label"])?,
        )?;
        u.set(
            this,
            "btn_next_frame",
            u.path(this, &["bottomPanel", "btn_next_frame"])?,
        )?;
        u.set(
            this,
            "btn_camera",
            u.path(this, &["bottomPanel", "btn_camera"])?,
        )?;
        u.send(
            u.get(this, "btn_camera")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCameraChange")?],
        )?;
        u.send(
            u.get(this, "btn_previous_label")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onLabelChange")?],
        )?;
        u.send(
            u.get(this, "btn_next_label")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onLabelChange")?],
        )?;
        u.send(
            u.get(this, "btn_previous_frame")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onFrameChange")?],
        )?;
        u.send(
            u.get(this, "btn_next_frame")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onFrameChange")?],
        )?;
        u.send(
            u.get(this, "btn_start")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onMoveClicked")?],
        )?;
        u.send(
            u.get(this, "btn_end")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onMoveClicked")?],
        )?;
        u.send(
            u.get(this, "playersBar")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPlayerClikedClicked")?],
        )?;
        u.send(
            u.get(this, "freeViewButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onFreeViewClicked")?],
        )?;
        u.set(this, "_ignoreEvent", Flag(false))?;
        u.set(this, "offset", Number(10.0))?;
        u.set(
            u.get(this, "bottomPanel")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["bottomPanel", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["bottomPanel", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["bottomPanel", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["bottomPanel", "layoutData"])?,
            "offsetV",
            Number(-(u.number(u.get(this, "offset")?))),
        )?;
        u.set(
            u.get(this, "labelsBar")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["labelsBar", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["labelsBar", "layoutData"])?,
            "alignH",
            u.text("left"),
        )?;
        u.set(
            u.path(this, &["labelsBar", "layoutData"])?,
            "offsetH",
            u.get(this, "offset")?,
        )?;
        u.set(
            u.path(this, &["labelsBar", "layoutData"])?,
            "offsetV",
            Number(-25.0),
        )?;
        u.set(
            u.get(this, "playersBar")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["playersBar", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["playersBar", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["playersBar", "layoutData"])?,
            "offsetH",
            Number(-(u.number(u.get(this, "offset")?))),
        )?;
        u.set(
            u.path(this, &["playersBar", "layoutData"])?,
            "offsetV",
            Number(-25.0),
        )?;
        u.set(
            this,
            "optionsContainer",
            u.construct(u.class("MovieClip")?, &[])?,
        )?;
        u.set(
            u.get(this, "optionsContainer")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["optionsContainer", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["optionsContainer", "layoutData"])?,
            "alignH",
            u.text("left"),
        )?;
        u.set(
            u.path(this, &["optionsContainer", "layoutData"])?,
            "offsetH",
            u.get(this, "offset")?,
        )?;
        u.set(
            u.path(this, &["optionsContainer", "layoutData"])?,
            "offsetV",
            Number(-25.0),
        )?;
        u.send(this, "addChild", &[u.get(this, "optionsContainer")?])?;
        u.set(
            this,
            "layout",
            u.construct(u.class("scaleform.clik.layout.Layout")?, &[])?,
        )?;
        u.set(u.get(this, "layout")?, "tiedToStageSize", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "layout")?])?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
            ],
        )?;
        u.send(this, "onStageResize", &[])?;
        u.set(u.get(this, "btn_play")?, "selected", Flag(true))?;
        u.send(
            u.get(this, "stepper")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onStepperUpdate")?],
        )?;
        u.send(
            u.get(this, "btn_play")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPlayClicked")?],
        )?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onSliderUpdate")?],
        )?;
        u.set(u.get(this, "labelsBar")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "labelsBar")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "updateActiveLabel")?],
        )?;
        u.send(this, "checkLabelButtons", &[])?;
        u.set(
            this,
            "temp_data",
            u.record(&[
                ("min_replay_speed", Number(0.20111111)),
                ("max_replay_speed", Number(1.999995)),
                ("replay_speed_step_size", Number(0.092)),
                ("match_time", Number(1000.0)),
                (
                    "labels",
                    u.list(&[
                        u.record(&[("label", u.text("match_strt")), ("time", Number(200.0))]),
                        u.record(&[("label", u.text("0:1")), ("time", Number(500.0))]),
                        u.record(&[("label", u.text("0:2")), ("time", Number(750.0))]),
                    ]),
                ),
            ]),
        )?;
        u.set(this, "temp_players", u.list(&[]))?;
        u.set(this, "i", Number(0.0))?;
        while u.compare(u.get(this, "i")?, Number(8.0), Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "temp_players")?,
                "push",
                &[u.record(&[
                    ("id", u.get(this, "i")?),
                    ("name", u.plus(u.text("Player"), u.get(this, "i")?)),
                    (
                        "team",
                        if u.compare(u.get(this, "i")?, Number(4.0), Comparison::Less) {
                            Number(1.0)
                        } else {
                            Number(2.0)
                        },
                    ),
                ])],
            )?;
            u.set(this, "i", Number((u.number(u.get(this, "i")?)) + 1.0))?;
        }
        u.set(this, "temp_options", u.list(&[]))?;
        u.set(this, "i", Number(0.0))?;
        while u.compare(u.get(this, "i")?, Number(6.0), Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "temp_options")?,
                "push",
                &[u.record(&[
                    ("id", u.get(this, "i")?),
                    ("value", u.get(this, "i")?),
                    ("minimum", Number(0.0)),
                    ("maximum", Number(10.0)),
                    ("show_checkbox", Flag(true)),
                    ("selected", Flag(true)),
                    (
                        "label",
                        u.plus(
                            u.text("habahaba"),
                            u.send(u.get(this, "i")?, "toString", &[])?,
                        ),
                    ),
                ])],
            )?;
            u.set(this, "i", Number((u.number(u.get(this, "i")?)) + 1.0))?;
        }
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isGFxPlayer")?) {
            u.send(this, "set_scene_settings", &[u.get(this, "temp_options")?])?;
            u.send(this, "show_scene_options", &[Flag(true)])?;
            u.send(this, "setData", &[u.get(this, "temp_data")?])?;
            u.send(this, "set_camera_smooth", &[Flag(true)])?;
        }
        u.set(u.get(this, "slider")?, "liveDragging", Flag(false))?;
        u.send(
            u.path(this, &["slider", "thumb"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "beginDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "inDrag", Flag(false))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SEEK_KEY_MS", Number(5000.0))?;
        u.set(this, "SEEK_TICK_MS", Number(50.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "scaleFactor", Number(1.0))?;
        u.set(this, "placesIn", u.list(&[]))?;
        u.set(this, "markerStarts", u.construct(u.class("Vector")?, &[])?)?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        u.send(this, "__setProp_labelsBar_", &[])?;
        u.send(this, "__setProp_playersBar_", &[])?;
        u.send(this, "__setProp_freeViewButton_", &[])?;
        Ok(Undefined)
    }
}
