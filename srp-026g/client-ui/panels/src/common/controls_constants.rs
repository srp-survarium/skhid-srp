use super::*;

pub mod constrain_mode {
    use super::*;
    pub const CONSTRAIN_MODE: Panel = Panel {
        name: "scaleform.clik.constants.ConstrainMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("COUNTER_SCALE", Kind::String),
            Field("REFLOW", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COUNTER_SCALE", u.text("counterScale"))?;
        u.set(this, "REFLOW", u.text("reflow"))?;
        Ok(Undefined)
    }
}

pub mod direction_mode {
    use super::*;
    pub const DIRECTION_MODE: Panel = Panel {
        name: "scaleform.clik.constants.DirectionMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HORIZONTAL", Kind::String),
            Field("VERTICAL", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HORIZONTAL", u.text("horizontal"))?;
        u.set(this, "VERTICAL", u.text("vertical"))?;
        Ok(Undefined)
    }
}

pub mod focus_mode {
    use super::*;
    pub const FOCUS_MODE: Panel = Panel {
        name: "scaleform.clik.constants.FocusMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("LOOP", Kind::String),
            Field("DEFAULT", Kind::String),
            Field("VERTICAL", Kind::String),
            Field("HORIZONTAL", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "LOOP", u.text("loop"))?;
        u.set(this, "DEFAULT", u.text("default"))?;
        u.set(this, "VERTICAL", u.text("focusModeVertical"))?;
        u.set(this, "HORIZONTAL", u.text("focusModeHorizontal"))?;
        Ok(Undefined)
    }
}

pub mod input_value {
    use super::*;
    pub const INPUT_VALUE: Panel = Panel {
        name: "scaleform.clik.constants.InputValue",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("KEY_DOWN", Kind::String),
            Field("KEY_UP", Kind::String),
            Field("KEY_HOLD", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KEY_DOWN", u.text("keyDown"))?;
        u.set(this, "KEY_UP", u.text("keyUp"))?;
        u.set(this, "KEY_HOLD", u.text("keyHold"))?;
        Ok(Undefined)
    }
}

pub mod invalidation_type {
    use super::*;
    pub const INVALIDATION_TYPE: Panel = Panel {
        name: "scaleform.clik.constants.InvalidationType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ALL", Kind::String),
            Field("SIZE", Kind::String),
            Field("STATE", Kind::String),
            Field("DATA", Kind::String),
            Field("SETTINGS", Kind::String),
            Field("RENDERERS", Kind::String),
            Field("SCROLL_BAR", Kind::String),
            Field("SELECTED_INDEX", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ALL", u.text("all"))?;
        u.set(this, "SIZE", u.text("size"))?;
        u.set(this, "STATE", u.text("state"))?;
        u.set(this, "DATA", u.text("data"))?;
        u.set(this, "SETTINGS", u.text("settings"))?;
        u.set(this, "RENDERERS", u.text("renderers"))?;
        u.set(this, "SCROLL_BAR", u.text("scrollBar"))?;
        u.set(this, "SELECTED_INDEX", u.text("selectedIndex"))?;
        Ok(Undefined)
    }
}

pub mod layout_mode {
    use super::*;
    pub const LAYOUT_MODE: Panel = Panel {
        name: "scaleform.clik.constants.LayoutMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ALIGN_NONE", Kind::String),
            Field("ALIGN_LEFT", Kind::String),
            Field("ALIGN_RIGHT", Kind::String),
            Field("ALIGN_CENTER", Kind::String),
            Field("ALIGN_TOP", Kind::String),
            Field("ALIGN_BOTTOM", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ALIGN_NONE", u.text("none"))?;
        u.set(this, "ALIGN_LEFT", u.text("left"))?;
        u.set(this, "ALIGN_RIGHT", u.text("right"))?;
        u.set(this, "ALIGN_CENTER", u.text("center"))?;
        u.set(this, "ALIGN_TOP", u.text("top"))?;
        u.set(this, "ALIGN_BOTTOM", u.text("bottom"))?;
        Ok(Undefined)
    }
}

pub mod navigation_code {
    use super::*;
    pub const NAVIGATION_CODE: Panel = Panel {
        name: "scaleform.clik.constants.NavigationCode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("UP", Kind::String),
            Field("DOWN", Kind::String),
            Field("LEFT", Kind::String),
            Field("RIGHT", Kind::String),
            Field("START", Kind::String),
            Field("BACK", Kind::String),
            Field("GAMEPAD_A", Kind::String),
            Field("GAMEPAD_B", Kind::String),
            Field("GAMEPAD_X", Kind::String),
            Field("GAMEPAD_Y", Kind::String),
            Field("GAMEPAD_L1", Kind::String),
            Field("GAMEPAD_L2", Kind::String),
            Field("GAMEPAD_L3", Kind::String),
            Field("GAMEPAD_R1", Kind::String),
            Field("GAMEPAD_R2", Kind::String),
            Field("GAMEPAD_R3", Kind::String),
            Field("GAMEPAD_START", Kind::String),
            Field("GAMEPAD_BACK", Kind::String),
            Field("ENTER", Kind::String),
            Field("ESCAPE", Kind::String),
            Field("END", Kind::String),
            Field("HOME", Kind::String),
            Field("PAGE_DOWN", Kind::String),
            Field("PAGE_UP", Kind::String),
            Field("TAB", Kind::String),
            Field("SHIFT_TAB", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "UP", u.text("up"))?;
        u.set(this, "DOWN", u.text("down"))?;
        u.set(this, "LEFT", u.text("left"))?;
        u.set(this, "RIGHT", u.text("right"))?;
        u.set(this, "START", u.text("start"))?;
        u.set(this, "BACK", u.text("back"))?;
        u.set(this, "GAMEPAD_A", u.text("enter-gamepad_A"))?;
        u.set(this, "GAMEPAD_B", u.text("escape-gamepad_B"))?;
        u.set(this, "GAMEPAD_X", u.text("gamepad_X"))?;
        u.set(this, "GAMEPAD_Y", u.text("gamepad_Y"))?;
        u.set(this, "GAMEPAD_L1", u.text("gamepad_L1"))?;
        u.set(this, "GAMEPAD_L2", u.text("gamepad_L2"))?;
        u.set(this, "GAMEPAD_L3", u.text("gamepad_L3"))?;
        u.set(this, "GAMEPAD_R1", u.text("gamepad_R1"))?;
        u.set(this, "GAMEPAD_R2", u.text("gamepad_R2"))?;
        u.set(this, "GAMEPAD_R3", u.text("gamepad_R3"))?;
        u.set(this, "GAMEPAD_START", u.text("start"))?;
        u.set(this, "GAMEPAD_BACK", u.text("back"))?;
        u.set(this, "ENTER", u.text("enter-gamepad_A"))?;
        u.set(this, "ESCAPE", u.text("escape-gamepad_B"))?;
        u.set(this, "END", u.text("end"))?;
        u.set(this, "HOME", u.text("home"))?;
        u.set(this, "PAGE_DOWN", u.text("pageDown"))?;
        u.set(this, "PAGE_UP", u.text("pageUp"))?;
        u.set(this, "TAB", u.text("tab"))?;
        u.set(this, "SHIFT_TAB", u.text("shifttab"))?;
        Ok(Undefined)
    }
}

pub mod scroll_bar_direction {
    use super::*;
    pub const SCROLL_BAR_DIRECTION: Panel = Panel {
        name: "scaleform.clik.constants.ScrollBarDirection",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HORIZONTAL", Kind::String),
            Field("VERTICAL", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HORIZONTAL", u.text("horizontal"))?;
        u.set(this, "VERTICAL", u.text("vertical"))?;
        Ok(Undefined)
    }
}

pub mod scroll_bar_track_mode {
    use super::*;
    pub const SCROLL_BAR_TRACK_MODE: Panel = Panel {
        name: "scaleform.clik.constants.ScrollBarTrackMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SCROLL_PAGE", Kind::String),
            Field("SCROLL_TO_CURSOR", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SCROLL_PAGE", u.text("scrollPage"))?;
        u.set(this, "SCROLL_TO_CURSOR", u.text("scrollToCursor"))?;
        Ok(Undefined)
    }
}

pub mod wrapping_mode {
    use super::*;
    pub const WRAPPING_MODE: Panel = Panel {
        name: "scaleform.clik.constants.WrappingMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NORMAL", Kind::String),
            Field("STICK", Kind::String),
            Field("WRAP", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NORMAL", u.text("normal"))?;
        u.set(this, "STICK", u.text("stick"))?;
        u.set(this, "WRAP", u.text("wrap"))?;
        Ok(Undefined)
    }
}
