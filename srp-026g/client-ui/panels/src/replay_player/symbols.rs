use super::*;

pub const MC37: Panel = Panel {
    name: "mc37",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const MC38: Panel = Panel {
    name: "mc38",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const MC39: Panel = Panel {
    name: "mc39",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const MC40: Panel = Panel {
    name: "mc40",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const SLIDER_SRV_F: Panel = Panel {
    name: "SliderSrvF",
    base: "survarium.controls.SliderTrack",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod slider_thumb_replay {
    use super::*;
    pub const SLIDER_THUMB_REPLAY: Panel = Panel {
        name: "sliderThumbReplay",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod slider_track_rp {
    use super::*;
    pub const SLIDER_TRACK_RP: Panel = Panel {
        name: "sliderTrackRp",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod slider_track_sel_rp {
    use super::*;
    pub const SLIDER_TRACK_SEL_RP: Panel = Panel {
        name: "sliderTrackSelRp",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button4 {
    use super::*;
    pub const SV_BUTTON4: Panel = Panel {
        name: "SvButton4",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button5 {
    use super::*;
    pub const SV_BUTTON5: Panel = Panel {
        name: "SvButton5",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button6 {
    use super::*;
    pub const SV_BUTTON6: Panel = Panel {
        name: "SvButton6",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button7 {
    use super::*;
    pub const SV_BUTTON7: Panel = Panel {
        name: "SvButton7",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button9 {
    use super::*;
    pub const SV_BUTTON9: Panel = Panel {
        name: "SvButton9",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button_camera {
    use super::*;
    pub const SV_BUTTON_CAMERA: Panel = Panel {
        name: "SvButtonCamera",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button_player_renderer {
    use super::*;
    pub const SV_BUTTON_PLAYER_RENDERER: Panel = Panel {
        name: "SvButtonPlayerRenderer",
        base: "survarium.buttons.PlayerViewButton",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method(
                "__setProp_btnFirstView_SvButtonPlayerRenderer_",
                __set_prop_btn_first_view_sv_button_player_renderer_,
            ),
            Method(
                "__setProp_btnThirdView_SvButtonPlayerRenderer_",
                __set_prop_btn_third_view_sv_button_player_renderer_,
            ),
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_btn_first_view_sv_button_player_renderer_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnFirstView")?,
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

        u.set(u.get(this, "btnFirstView")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnFirstView")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnFirstView")?, "data", u.text(""))?;
        u.set(u.get(this, "btnFirstView")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btnFirstView")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "btnFirstView")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnFirstView")?, "label", u.text("1st"))?;
        u.set(u.get(this, "btnFirstView")?, "selected", Flag(false))?;
        u.set(u.get(this, "btnFirstView")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnFirstView")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnFirstView")?,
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

    fn __set_prop_btn_third_view_sv_button_player_renderer_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnThirdView")?,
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

        u.set(u.get(this, "btnThirdView")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnThirdView")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnThirdView")?, "data", u.text(""))?;
        u.set(u.get(this, "btnThirdView")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btnThirdView")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "btnThirdView")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnThirdView")?, "label", u.text("3rd"))?;
        u.set(u.get(this, "btnThirdView")?, "selected", Flag(false))?;
        u.set(u.get(this, "btnThirdView")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnThirdView")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnThirdView")?,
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
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.PlayerViewButton", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        u.send(this, "__setProp_btnFirstView_SvButtonPlayerRenderer_", &[])?;
        u.send(this, "__setProp_btnThirdView_SvButtonPlayerRenderer_", &[])?;
        Ok(Undefined)
    }
}
