use super::*;

impl View {
    pub(in crate::ui) fn start_native(&self, name: Name, class: V) -> Reply {
        let constants: &[(&str, &str)] = match name {
            "Event" => &[
                ("ACTIVATE", "activate"),
                ("ADDED", "added"),
                ("ADDED_TO_STAGE", "addedToStage"),
                ("CANCEL", "cancel"),
                ("CHANGE", "change"),
                ("CHANNEL_MESSAGE", "channelMessage"),
                ("CLOSE", "close"),
                ("COMPLETE", "complete"),
                ("CONNECT", "connect"),
                ("DEACTIVATE", "deactivate"),
                ("ENTER_FRAME", "enterFrame"),
                ("EXIT_FRAME", "exitFrame"),
                ("FRAME_CONSTRUCTED", "frameConstructed"),
                ("MOUSE_LEAVE", "mouseLeave"),
                ("OPEN", "open"),
                ("REMOVED", "removed"),
                ("REMOVED_FROM_STAGE", "removedFromStage"),
                ("RENDER", "render"),
                ("RESIZE", "resize"),
                ("SCROLL", "scroll"),
                ("SELECT", "select"),
            ],
            "MouseEvent" => &[
                ("CLICK", "click"),
                ("DOUBLE_CLICK", "doubleClick"),
                ("MOUSE_DOWN", "mouseDown"),
                ("MOUSE_UP", "mouseUp"),
                ("MOUSE_MOVE", "mouseMove"),
                ("MOUSE_OVER", "mouseOver"),
                ("MOUSE_OUT", "mouseOut"),
                ("MOUSE_WHEEL", "mouseWheel"),
                ("ROLL_OUT", "rollOut"),
                ("ROLL_OVER", "rollOver"),
            ],
            "FocusEvent" => &[
                ("FOCUS_IN", "focusIn"),
                ("FOCUS_OUT", "focusOut"),
                ("KEY_FOCUS_CHANGE", "keyFocusChange"),
                ("MOUSE_FOCUS_CHANGE", "mouseFocusChange"),
            ],
            "KeyboardEvent" => &[("KEY_DOWN", "keyDown"), ("KEY_UP", "keyUp")],
            "TextEvent" => &[("LINK", "link"), ("TEXT_INPUT", "textInput")],
            "TimerEvent" => &[("TIMER", "timer"), ("TIMER_COMPLETE", "timerComplete")],
            "TextFieldAutoSize" | "TextFormatAlign" => &[
                ("NONE", "none"),
                ("CENTER", "center"),
                ("LEFT", "left"),
                ("RIGHT", "right"),
                ("JUSTIFY", "justify"),
            ],
            "TextFieldType" => &[("DYNAMIC", "dynamic"), ("INPUT", "input")],
            "StageAlign" => &[("TOP", "T"), ("BOTTOM", "B"), ("TOP_LEFT", "TL")],
            "StageScaleMode" => &[("NO_SCALE", "noScale")],
            "PixelSnapping" => &[("ALWAYS", "always"), ("NEVER", "never"), ("AUTO", "auto")],
            "BlendMode" => &[("MULTIPLY", "multiply"), ("NORMAL", "normal")],
            "GradientType" => &[("LINEAR", "linear"), ("RADIAL", "radial")],
            _ => &[],
        };
        for &(key, value) in constants {
            self.write_field(class, key, self.text(value))?;
        }
        let numbers: &[(&str, f64)] = match name {
            "Array" => &[
                ("CASEINSENSITIVE", 1.),
                ("DESCENDING", 2.),
                ("NUMERIC", 16.),
            ],
            "EventPhase" => &[
                ("CAPTURING_PHASE", 1.),
                ("AT_TARGET", 2.),
                ("BUBBLING_PHASE", 3.),
            ],
            "Math" => &[("PI", std::f64::consts::PI)],
            "Number" => &[
                ("MAX_VALUE", f64::MAX),
                ("NaN", f64::NAN),
                ("NEGATIVE_INFINITY", f64::NEG_INFINITY),
                ("POSITIVE_INFINITY", f64::INFINITY),
            ],
            "int" => &[
                ("MIN_VALUE", i32::MIN as f64),
                ("MAX_VALUE", i32::MAX as f64),
            ],
            "uint" => &[("MIN_VALUE", 0.), ("MAX_VALUE", u32::MAX as f64)],
            "Keyboard" => &[
                ("BACK", 0x01000016 as f64),
                ("BACKSPACE", 8.),
                ("TAB", 9.),
                ("ENTER", 13.),
                ("ESCAPE", 27.),
                ("SPACE", 32.),
                ("PAGE_UP", 33.),
                ("PAGE_DOWN", 34.),
                ("END", 35.),
                ("HOME", 36.),
                ("LEFT", 37.),
                ("UP", 38.),
                ("RIGHT", 39.),
                ("DOWN", 40.),
                ("DELETE", 46.),
                ("M", 77.),
                ("R", 82.),
                ("U", 85.),
                ("W", 87.),
            ],
            _ => &[],
        };
        for &(key, value) in numbers {
            self.write_field(class, key, Number(value))?;
        }
        match name {
            "ApplicationDomain" => {
                let current = self.allocate(name, Body::Record);
                self.write_field(class, "currentDomain", current)?;
            }
            "ExternalInterface" => {
                self.write_field(class, "available", Flag(true))?;
            }
            _ if data::name(name).is_some() => return self.load_table(name, class),
            _ => {}
        }
        Ok(Undefined)
    }
}
