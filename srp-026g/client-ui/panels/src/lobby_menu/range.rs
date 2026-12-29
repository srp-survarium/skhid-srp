use super::*;

pub mod desk_mode {
    use super::*;
    pub const DESK_MODE: Panel = Panel {
        name: "survarium.range.DeskMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_on", Kind::Reference),
            Read("on", get_on),
            Read("listing", get_listing),
            Read("listX", get_list_x),
            Read("listY", get_list_y),
            Read("fitting", get_fitting),
            Method("begin", begin),
            Method("point", point),
            Method("choose", choose),
            Method("background", background),
            Method("back", back),
            Method("filter", filter),
            Method("end", end),
            Method("preview", preview),
            Method("pick", pick),
            Method("refused", refused),
        ],
        instance: &[
            Field("root", Kind::Reference),
            Field("hidden", Kind::Reference),
            Field("focus", Kind::Reference),
            Field("dim", Kind::Reference),
            Field("list", Kind::Reference),
            Field("restore", Kind::Reference),
            Field("workshop", Kind::Reference),
            Field("hand", Kind::Uint),
            Field("start", Kind::Reference),
            Field("shown", Kind::Reference),
            Field("hover", Kind::Reference),
            Field("since", Kind::Int),
            Field("weaponsSearch", Kind::String),
            Field("weaponsScroll", Kind::Number),
            Method("show", show),
            Method("hovered", hovered),
            Method("look", look),
            Method("hideWorkshop", hide_workshop),
            Method("closed", closed),
            Method("focusPreview", focus_preview),
        ],
        start: None,
        create: Some(build),
    };

    fn get_on(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_on")?.missing()))
    }

    fn get_listing(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = u.get(this, "on")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.path(this, &["_on", "list"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["_on", "list", "visible"])?
            }
        })))
    }

    fn get_list_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["_on", "list", "x"])?)))
    }

    fn get_list_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["_on", "list", "y"])?)))
    }

    fn get_fitting(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = u.get(this, "on")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.path(this, &["_on", "workshop"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.path(this, &["_on", "workshop", "sandbox"])?.missing())
            }
        })))
    }

    fn begin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let root = Value::arg(args, 0);
        let inventory = Value::arg(args, 1);
        let workshop = Value::arg(args, 2);
        let gun = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let start = Value::arg(args, 4);
        if u.truth(u.get(this, "on")?) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_on",
            u.construct(u.class("survarium.range.DeskMode")?, &[])?,
        )?;
        u.send(
            u.get(this, "_on")?,
            "show",
            &[root, inventory, workshop, gun, start],
        )?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let root = Value::arg(args, 0);
        let inventory = Value::arg(args, 1);
        let workshop = Value::arg(args, 2);
        let gun = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let start = Value::arg(args, 4);

        let mut child: Value;

        u.set(this, "root", root)?;
        u.set(this, "list", inventory)?;
        u.set(this, "workshop", workshop)?;
        u.set(this, "hand", gun)?;
        u.set(this, "start", start)?;
        u.set(this, "focus", u.path(root, &["stage", "focus"])?)?;
        u.set(u.get(root, "stage")?, "focus", root)?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(root, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(root, "getChildAt", &[i])?;
            if u.truth(u.get(child, "visible")?) {
                u.send(u.get(this, "hidden")?, "push", &[child])?;
                u.set(child, "visible", Flag(false))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            this,
            "restore",
            u.send(u.get(this, "list")?, "showDesk", &[])?,
        )?;
        let width = Number(u.number(u.get(u.class("MainScene")?, "stageWidth")?));
        let height = Number(u.number(u.get(u.class("MainScene")?, "stageHeight")?));
        let middle = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                Number(((u.number(u.path(this, &["list", "x"])?)) - (212.0)) / (2.0)),
            ],
        )?));
        let centre = Number(f64::from(u.int(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number(((1000.0) * (u.number(middle))) / (u.number(width)))],
        )?) as u32))) as u32));
        let light = u.construct(u.class("Matrix")?, &[])?;
        u.send(
            light,
            "createGradientBox",
            &[
                Number((u.number(middle)) * (2.4)),
                height,
                Number(0.0),
                Number((-(u.number(middle))) * (0.2)),
                Number((-(u.number(height))) * (0.06)),
            ],
        )?;
        u.send(
            u.path(this, &["dim", "graphics"])?,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "RADIAL")?,
                u.list(&[Number(198668.0), Number(198668.0), Number(198668.0)]),
                u.list(&[Number(0.06), Number(0.17), Number(0.78)]),
                u.list(&[Number(0.0), Number(132.0), Number(255.0)]),
                light,
            ],
        )?;
        u.send(
            u.path(this, &["dim", "graphics"])?,
            "drawRect",
            &[
                Number(-4096.0),
                Number(-4096.0),
                Number(12288.0),
                Number(12288.0),
            ],
        )?;
        u.send(u.path(this, &["dim", "graphics"])?, "endFill", &[])?;
        u.send(
            u.get(this, "dim")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "focusPreview")?,
            ],
        )?;
        u.send(root, "addChildAt", &[u.get(this, "dim")?, Number(0.0)])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("srp_desk_view"), centre],
        )?;
        let kit = if u.equals(gun, Number(0.0)) {
            u.send(u.get(this, "list")?, "kitWeaponDicts", &[])?
        } else {
            u.list(&[gun])
        };
        let rows = u.path(this, &["list", "itemsTileList", "dataProvider"])?;
        let mut index = Number(0.0);
        while u.compare(index, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.truth(u.get(kit, "length")?))
                && (u.equals(
                    u.get(u.at(rows, index)?, "dictId")?,
                    u.at(kit, Number(0.0))?,
                ))
            {
                u.send(
                    u.path(this, &["list", "itemsTileList"])?,
                    "forceScrollToSelected",
                    &[index],
                )?;
                break;
            }
            index = Number(f64::from(u.int(Number((u.number(index)) + 1.0))));
        }
        if u.truth(u.get(rows, "length")?) {
            u.send(
                this,
                "look",
                &[u.at(
                    rows,
                    if u.compare(index, u.get(rows, "length")?, Comparison::Less) {
                        index
                    } else {
                        Number(0.0)
                    },
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn point(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if !(u.truth(u.get(this, "on")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.path(this, &["_on", "root"])?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.path(this, &["_on", "hovered"])?,
            ],
        )?;
        u.set(u.get(this, "_on")?, "hover", item)?;
        if (((!(u.truth(u.get(this, "fitting")?))) && (!item.missing()))
            && (!u.equals(item, u.path(this, &["_on", "shown"])?)))
            && (u.truth(u.send(u.class("survarium.range.RangeEntry")?, "offered", &[item])?))
        {
            u.set(u.get(this, "_on")?, "since", u.builtin(Builtin::Time, &[])?)?;
            u.send(
                u.path(this, &["_on", "root"])?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.path(this, &["_on", "hovered"])?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn hovered(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            Number((u.number(u.builtin(Builtin::Time, &[])?)) - (u.number(u.get(this, "since")?))),
            Number(140.0),
            Comparison::Less,
        ) {
            return Ok(Undefined);
        }
        u.send(this, "look", &[u.get(this, "hover")?])?;
        u.send(u.class("survarium.range.DeskMode")?, "point", &[Null])?;
        Ok(Undefined)
    }

    fn look(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.set(this, "shown", item)?;
        u.send(
            u.class("survarium.range.DeskMode")?,
            "preview",
            &[u.send(
                u.get(this, "workshop")?,
                "sandboxFor",
                &[
                    item,
                    if u.equals(u.get(item, "dictId")?, u.get(this, "hand")?) {
                        u.get(this, "start")?
                    } else {
                        Null
                    },
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn choose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if (!(u.truth(u.get(this, "on")?))) || (item.missing()) {
            return Ok(Undefined);
        }
        u.send(this, "point", &[Null])?;
        u.set(
            u.path(this, &["_on", "root", "stage"])?,
            "focus",
            u.path(this, &["_on", "root"])?,
        )?;
        if u.truth(u.get(this, "fitting")?) {
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "sandboxTakes",
                &[item],
            )?;
            return Ok(Undefined);
        }
        if !(u.truth(u.send(u.class("survarium.range.RangeEntry")?, "offered", &[item])?)) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "_on")?, "shown", item)?;
        u.set(
            u.get(this, "_on")?,
            "weaponsSearch",
            u.path(this, &["_on", "list", "deskSearch"])?,
        )?;
        u.set(
            u.get(this, "_on")?,
            "weaponsScroll",
            u.path(this, &["_on", "list", "scrollBar", "position"])?,
        )?;
        let window = u.path(this, &["_on", "workshop"])?;
        u.set(window, "visible", Flag(true))?;
        u.send(u.path(this, &["_on", "root"])?, "addChild", &[window])?;
        u.send(
            window,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CLOSE")?,
                u.path(this, &["_on", "closed"])?,
            ],
        )?;
        u.send(
            window,
            "openSandbox",
            &[
                item,
                if u.equals(u.get(item, "dictId")?, u.path(this, &["_on", "hand"])?) {
                    u.path(this, &["_on", "start"])?
                } else {
                    Null
                },
            ],
        )?;
        u.send(this, "filter", &[])?;
        Ok(Undefined)
    }

    fn hide_workshop(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "workshop")?,
            "removeEventListener",
            &[u.get(u.class("Event")?, "CLOSE")?, u.get(this, "closed")?],
        )?;
        u.set(u.get(this, "workshop")?, "visible", Flag(false))?;
        if u.equals(u.path(this, &["workshop", "parent"])?, u.get(this, "root")?) {
            u.send(
                u.get(this, "root")?,
                "removeChild",
                &[u.get(this, "workshop")?],
            )?;
        }
        Ok(Undefined)
    }

    fn closed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "hideWorkshop", &[])?;
        u.set(
            u.get(this, "list")?,
            "deskSearch",
            u.get(this, "weaponsSearch")?,
        )?;
        u.set(
            u.path(this, &["list", "scrollBar"])?,
            "position",
            u.get(this, "weaponsScroll")?,
        )?;
        u.send(this, "look", &[u.get(this, "shown")?])?;
        Ok(Undefined)
    }

    fn background(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = u.get(this, "on")?;
            if !u.truth(test) {
                test
            } else {
                Flag(target == u.path(this, &["_on", "dim"])?)
            }
        })))
    }

    fn focus_preview(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["root", "stage"])?,
            "focus",
            u.get(this, "root")?,
        )?;
        Ok(Undefined)
    }

    fn back(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "fitting")?) {
            u.send(u.path(this, &["_on", "workshop"])?, "closePopup", &[])?;
        }
        Ok(Undefined)
    }

    fn filter(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "fitting")?) {
            u.set(u.path(this, &["_on", "list"])?, "deskSearch", u.text(""))?;
        }
        Ok(Undefined)
    }

    fn end(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tell = Flag(u.truth(Value::arg(args, 0)));

        let mut child: Value;
        let mode = u.get(this, "_on")?;
        if mode.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(mode, "dim")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(mode, "focusPreview")?,
            ],
        )?;
        u.send(this, "point", &[Null])?;
        if u.truth(u.get(this, "fitting")?) {
            u.send(
                u.get(mode, "workshop")?,
                "removeEventListener",
                &[u.get(u.class("Event")?, "CLOSE")?, u.get(mode, "closed")?],
            )?;
            u.send(u.get(mode, "workshop")?, "closePopup", &[])?;
            u.send(mode, "hideWorkshop", &[])?;
        }
        u.send(mode, "restore", &[])?;
        u.send(u.get(mode, "root")?, "removeChild", &[u.get(mode, "dim")?])?;
        {
            let iteration_values = u.get(mode, "hidden")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                child = u.at(iteration_values, key_of)?;
                u.set(child, "visible", Flag(true))?;
            }
        }
        u.set(
            u.path(mode, &["root", "stage"])?,
            "focus",
            if (!u.get(mode, "focus")?.missing()) && (!u.path(mode, &["focus", "stage"])?.missing())
            {
                u.get(mode, "focus")?
            } else {
                Null
            },
        )?;
        u.set(this, "_on", Null)?;
        if u.truth(tell) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("srp_desk_close")],
            )?;
        }
        Ok(Undefined)
    }

    fn preview(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let sandbox = Value::arg(args, 0);
        if ((!(u.truth(u.get(this, "on")?))) || (sandbox.missing()))
            || (u.equals(u.get(sandbox, "round")?, Number(0.0)))
        {
            return Ok(Undefined);
        }
        u.send(
            u.get(u.class("ExternalInterface")?, "call")?,
            "apply",
            &[
                Null,
                u.send(
                    u.list(&[u.text("srp_desk_preview")]),
                    "concat",
                    &[u.send(sandbox, "deskBuild", &[])?],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let sandbox = Value::arg(args, 0);
        if ((!(u.truth(u.get(this, "on")?))) || (sandbox.missing()))
            || (u.equals(u.get(sandbox, "round")?, Number(0.0)))
        {
            return Ok(Flag(false));
        }
        u.send(
            u.get(u.class("ExternalInterface")?, "call")?,
            "apply",
            &[
                Null,
                u.send(
                    u.list(&[u.text("srp_desk_pick")]),
                    "concat",
                    &[u.send(sandbox, "deskBuild", &[])?],
                )?,
            ],
        )?;
        Ok(Flag(true))
    }

    fn refused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "on")?) {
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[
                    u.text("ok"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_desk_refused")],
                    )?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "hidden", u.list(&[]))?;
        u.set(this, "dim", u.construct(u.class("Sprite")?, &[])?)?;
        u.base_init(this, "Object", &[])?;
        Ok(Undefined)
    }
}

pub mod range_entry {
    use super::*;
    pub const RANGE_ENTRY: Panel = Panel {
        name: "survarium.range.RangeEntry",
        base: "Event",
        interfaces: &[],
        shared: &[Field("CHOSEN", Kind::String), Method("offered", offered)],
        instance: &[Field("item", Kind::Reference), Method("clone", clone)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn offered(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!item.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(u.get(item, "isStack")?)))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "isWeaponCategory",
                        &[Number(f64::from(u.int(u.get(item, "category")?)))],
                    )?
                }
            };
            if !u.truth(test) {
                test
            } else {
                {
                    let test = u.get(u.class("survarium.range.DeskMode")?, "on")?;
                    if u.truth(test) {
                        test
                    } else {
                        u.send(u.class("survarium.range.RangeLaunch")?, "canGo", &[])?
                    }
                }
            }
        })))
    }

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("survarium.range.RangeEntry")?,
            &[u.get(this, "type")?, u.get(this, "item")?],
        )
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CHOSEN", u.text("rangeChosen"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let item = Value::arg(args, 1);
        u.base_init(this, "Event", &[type_])?;
        u.set(this, "item", item)?;
        Ok(Undefined)
    }
}

pub mod range_launch {
    use super::*;
    pub const RANGE_LAUNCH: Panel = Panel {
        name: "survarium.range.RangeLaunch",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("RANGE_START", Kind::Int),
            Field("POLLS", Kind::Int),
            Field("STARTING_LIFE_MS", Kind::Int),
            Field("IDLE", Kind::Int),
            Field("ASKING", Kind::Int),
            Field("SESSION_NONE", Kind::Int),
            Field("SESSION_STARTING", Kind::Int),
            Field("SESSION_PLAYING", Kind::Int),
            Field("REFUSALS", Kind::Reference),
            Field("KEY_PREPARING", Kind::String),
            Field("KEY_FAILED", Kind::String),
            Field("KEY_NO_ANSWER", Kind::String),
            Field("_phase", Kind::Int),
            Field("_polls", Kind::Int),
            Field("_prepared", Kind::Boolean),
            Field("_session", Kind::Int),
            Field("_startedAt", Kind::Int),
            Field("_timer", Kind::Reference),
            Field("_box", Kind::Reference),
            Field("_boxData", Kind::Reference),
            Field("_boxText", Kind::String),
            Method("ownedText", owned_text),
            Method("canGo", can_go),
            Read("running", get_running),
            Read("shownText", get_shown_text),
            Method("start", start),
            Method("onTimer", on_timer),
            Method("tick", tick),
            Method("take", take),
            Method("answer", answer),
            Method("lobbyGone", lobby_gone),
            Method("takeResults", take_results),
            Method("onCancel", on_cancel),
            Method("end", end),
            Method("stopTimer", stop_timer),
            Method("show", show),
            Method("dropBox", drop_box),
            Method("sendAsk", send_ask),
            Method("sendPoll", send_poll),
            Method("clickLink", click_link),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn owned_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weapon_dict = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let item_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        Ok(u.coerce(
            u.add(&[u.text("SR1;"), weapon_dict, u.text(";"), item_id]),
            Kind::String,
        ))
    }

    fn can_go(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "_phase")?, u.get(this, "IDLE")?) {
            return Ok(Flag(false));
        }
        if (!u
            .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
            .missing())
            && (u.truth(u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
                "marked",
                &[],
            )?))
        {
            return Ok(Flag(false));
        }
        if (u.truth(u.get(u.class("MainScene")?, "activeMatchMaking")?))
            || (u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?))
        {
            return Ok(Flag(false));
        }
        Ok(Flag(true))
    }

    fn get_running(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            !u.equals(u.get(this, "_phase")?, u.get(this, "IDLE")?),
        ))
    }

    fn get_shown_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !u.get(this, "_box")?.missing() {
                u.get(this, "_boxText")?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        if (((!u.equals(u.get(this, "_phase")?, u.get(this, "IDLE")?)) || (text.missing()))
            || (!u.equals(u.send(text, "indexOf", &[u.text("SR1;")])?, Number(0.0))))
            || (u.compare(u.get(text, "length")?, Number(255.0), Comparison::Greater))
        {
            return Ok(Flag(false));
        }
        u.set(this, "_phase", u.get(this, "ASKING")?)?;
        u.set(this, "_polls", Number(0.0))?;
        u.set(this, "_prepared", Flag(false))?;
        u.set(this, "_session", u.get(this, "SESSION_NONE")?)?;
        u.send(this, "sendAsk", &[text])?;
        u.send(
            this,
            "show",
            &[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.get(this, "KEY_PREPARING")?],
                )?,
                Flag(true),
            ],
        )?;
        if u.get(this, "_timer")?.missing() {
            u.set(
                this,
                "_timer",
                u.construct(u.class("Timer")?, &[Number(1000.0), Number(0.0)])?,
            )?;
            u.send(
                u.get(this, "_timer")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER")?,
                    u.get(this, "onTimer")?,
                ],
            )?;
        }
        u.send(u.get(this, "_timer")?, "reset", &[])?;
        u.send(u.get(this, "_timer")?, "start", &[])?;
        Ok(Flag(true))
    }

    fn on_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "tick", &[])?;
        Ok(Undefined)
    }

    fn tick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "_phase")?, u.get(this, "ASKING")?) {
            u.send(this, "stopTimer", &[])?;
            return Ok(Undefined);
        }
        if u.compare(
            u.get(this, "_polls")?,
            u.get(this, "POLLS")?,
            Comparison::GreaterEqual,
        ) {
            u.send(
                this,
                "end",
                &[u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.get(this, "KEY_NO_ANSWER")?],
                )?],
            )?;
            return Ok(Undefined);
        }
        u.set(this, "_polls", u.plus(u.get(this, "_polls")?, Number(1.0)))?;
        u.send(this, "sendPoll", &[])?;
        Ok(Undefined)
    }

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let first = if (!rows.missing())
            && (u.compare(u.get(rows, "length")?, Number(0.0), Comparison::Greater))
        {
            u.at(rows, Number(0.0))?
        } else {
            Null
        };
        if (first.missing())
            || (!u.equals(
                Number(u.number(u.get(first, "place")?)),
                u.get(this, "RANGE_START")?,
            ))
        {
            return Ok(Flag(false));
        }
        match (|| -> Reply<Option<Value>> {
            u.send(this, "answer", &[u.string(u.get(first, "nickname")?)])?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Flag(true))
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let key: Value;
        let fields = u.send(name, "split", &[u.text(";")])?;
        if (!u.equals(u.get(this, "_phase")?, u.get(this, "ASKING")?))
            || (!u.equals(u.at(fields, Number(0.0))?, u.text("R1")))
        {
            return Ok(Undefined);
        }
        'choice1: {
            let case_value = u.string(u.at(fields, Number(1.0))?);
            let choice = if case_value == u.text("prepare") {
                0
            } else if case_value == u.text("starting") {
                1
            } else if case_value == u.text("no") {
                2
            } else if case_value == u.text("none") {
                3
            } else {
                4
            };
            if choice == 0 {
                if !(u.truth(u.get(this, "_prepared")?)) {
                    u.set(this, "_prepared", Flag(true))?;
                    u.send(this, "clickLink", &[])?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if !u.equals(u.get(this, "_session")?, u.get(this, "SESSION_STARTING")?) {
                    u.set(this, "_session", u.get(this, "SESSION_STARTING")?)?;
                    u.set(this, "_startedAt", u.builtin(Builtin::Time, &[])?)?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                u.set(this, "_session", u.get(this, "SESSION_NONE")?)?;
                key = u.coerce(
                    u.at(
                        u.get(this, "REFUSALS")?,
                        u.string(u.at(fields, Number(2.0))?),
                    )?,
                    Kind::String,
                );
                u.send(
                    this,
                    "end",
                    &[u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[if !key.missing() {
                            key
                        } else {
                            u.get(this, "KEY_FAILED")?
                        }],
                    )?],
                )?;
                break 'choice1;
            }
            if choice <= 3 {
                u.send(this, "stopTimer", &[])?;
                u.set(this, "_phase", u.get(this, "IDLE")?)?;
                u.send(this, "dropBox", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn lobby_gone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stopTimer", &[])?;
        u.set(this, "_phase", u.get(this, "IDLE")?)?;
        u.send(this, "dropBox", &[])?;
        if (u.equals(u.get(this, "_session")?, u.get(this, "SESSION_STARTING")?))
            && (u.compare(
                Number(
                    (u.number(u.builtin(Builtin::Time, &[])?))
                        - (u.number(u.get(this, "_startedAt")?)),
                ),
                u.get(this, "STARTING_LIFE_MS")?,
                Comparison::LessEqual,
            ))
        {
            u.set(this, "_session", u.get(this, "SESSION_PLAYING")?)?;
        } else {
            u.set(this, "_session", u.get(this, "SESSION_NONE")?)?;
        }
        Ok(Undefined)
    }

    fn take_results(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ours = Flag(!u.equals(u.get(this, "_session")?, u.get(this, "SESSION_NONE")?));
        u.set(this, "_session", u.get(this, "SESSION_NONE")?)?;
        Ok(Flag(u.truth(ours)))
    }

    fn on_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stopTimer", &[])?;
        u.set(this, "_phase", u.get(this, "IDLE")?)?;
        u.set(this, "_box", Null)?;
        u.set(this, "_boxData", Null)?;
        u.set(this, "_boxText", Null)?;
        Ok(Undefined)
    }

    fn end(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(this, "stopTimer", &[])?;
        u.set(this, "_phase", u.get(this, "IDLE")?)?;
        u.send(this, "show", &[text, Flag(false)])?;
        Ok(Undefined)
    }

    fn stop_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_timer")?.missing() {
            u.send(u.get(this, "_timer")?, "stop", &[])?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let preparing = Flag(u.truth(Value::arg(args, 1)));

        let mut message = Null;
        u.send(this, "dropBox", &[])?;
        let data = u.record(&[
            ("text", text),
            (
                "label_cancel",
                if u.truth(preparing) {
                    Null
                } else {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("close")],
                    )?
                },
            ),
            ("onYes", u.get(this, "onCancel")?),
            ("onNo", u.get(this, "onCancel")?),
        ]);
        u.set(this, "_boxData", data)?;
        u.set(this, "_boxText", text)?;
        match (|| -> Reply<Option<Value>> {
            message = u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[u.text("apply"), data, Flag(true)],
            )?;
            u.set(this, "_box", message)?;
            if u.truth(message) {
                u.send(message, "validateNow", &[])?;
                if ((u.truth(u.get(message, "btnAccept")?))
                    && (u.truth(u.get(message, "btnCancel")?)))
                    && (u.truth(u.get(message, "background")?))
                {
                    u.set(u.get(message, "btnAccept")?, "visible", Flag(false))?;
                    u.set(u.get(message, "btnAccept")?, "enabled", Flag(false))?;
                    u.set(
                        u.get(message, "btnCancel")?,
                        "x",
                        Number(f64::from(u.int(u.plus(
                            u.path(message, &["background", "x"])?,
                            Number(
                                ((u.number(u.path(message, &["background", "width"])?))
                                    - (u.number(u.path(message, &["btnCancel", "width"])?)))
                                    / (2.0),
                            ),
                        )))),
                    )?;
                }
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn drop_box(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message = u.get(this, "_box")?;
        if !u.get(this, "_boxData")?.missing() {
            u.set(u.get(this, "_boxData")?, "onYes", Null)?;
            u.set(u.get(this, "_boxData")?, "onNo", Null)?;
        }
        u.set(this, "_box", Null)?;
        u.set(this, "_boxData", Null)?;
        u.set(this, "_boxText", Null)?;
        if !message.missing() {
            match (|| -> Reply<Option<Value>> {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "close",
                    &[
                        Number(f64::from(
                            u.int(u.send(message, "getMessageId", &[])?) as u32
                        )),
                        Flag(true),
                    ],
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

    fn send_ask(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("find_players"), text],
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

    fn send_poll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("request_players_range"),
                    u.get(this, "RANGE_START")?,
                    Number(1.0),
                ],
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

    fn click_link(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("video_tutorial_link_clicked")],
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

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RANGE_START", Number(2085000000.0))?;
        u.set(this, "POLLS", Number(210.0))?;
        u.set(this, "STARTING_LIFE_MS", Number(300000.0))?;
        u.set(this, "ASKING", Number(1.0))?;
        u.set(this, "SESSION_STARTING", Number(1.0))?;
        u.set(this, "SESSION_PLAYING", Number(2.0))?;
        u.set(
            this,
            "REFUSALS",
            u.record(&[
                ("2", u.text("st_srp_range_refused_bad")),
                ("3", u.text("st_srp_range_refused_busy")),
                ("4", u.text("st_srp_range_refused_old_game")),
                ("5", u.text("st_srp_range_refused_host")),
                ("6", u.text("st_srp_range_refused_no_map")),
                ("7", u.text("st_srp_range_refused_timed_out")),
                ("8", u.text("st_srp_range_refused_off")),
            ]),
        )?;
        u.set(this, "KEY_PREPARING", u.text("st_srp_range_preparing"))?;
        u.set(this, "KEY_FAILED", u.text("st_srp_range_failed"))?;
        u.set(this, "KEY_NO_ANSWER", u.text("st_srp_range_no_answer"))?;
        u.set(this, "_phase", u.get(this, "IDLE")?)?;
        u.set(this, "_session", u.get(this, "SESSION_NONE")?)?;
        Ok(Undefined)
    }
}

pub mod range_sandbox {
    use super::*;
    pub const RANGE_SANDBOX: Panel = Panel {
        name: "survarium.range.RangeSandbox",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SCOPE", Kind::Int),
            Field("PART_FIRST", Kind::Int),
            Field("PART_LAST", Kind::Int),
            Field("_open", Kind::Reference),
            Read("isOpen", get_is_open),
            Read("tryingItems", get_trying_items),
            Method("refuses", refuses),
            Method("partSet", part_set),
            Method("copy", copy),
        ],
        instance: &[
            Field("_weapon", Kind::Int),
            Field("_owned", Kind::Uint),
            Field("_held", Kind::Reference),
            Field("_side", Kind::Int),
            Field("_rounds", Kind::Reference),
            Field("_round", Kind::Int),
            Field("_startHeld", Kind::Reference),
            Field("_startSide", Kind::Int),
            Field("_startRound", Kind::Int),
            Method("begin", begin),
            Method("end", end),
            Read("weapon", get_weapon),
            Read("owned", get_owned),
            Method("heldIn", held_in),
            Method("dictIn", dict_in),
            Method("slots", slots),
            Method("put", put),
            Read("side", get_side),
            Write("side", set_side),
            Read("rounds", get_rounds),
            Read("round", get_round),
            Method("stepRound", step_round),
            Method("reset", reset),
            Method("text", text),
            Method("partsMask", parts_mask),
            Method("preview", preview),
            Method("deskBuild", desk_build),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_is_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_open")?.missing()))
    }

    fn get_trying_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "isOpen")?;
            if u.truth(test) {
                test
            } else {
                u.get(u.class("survarium.range.DeskMode")?, "listing")?
            }
        })))
    }

    fn refuses(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = u.coerce(Value::arg(args, 0), Kind::String);
        let _ = args.get(1).copied().unwrap_or(Null);
        if (u.get(this, "_open")?.missing())
            && (!(u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?)))
        {
            return Ok(Flag(false));
        }
        Ok(Flag(true))
    }

    fn begin(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u
            .get(u.class("survarium.range.RangeSandbox")?, "_open")?
            .missing())
            && (!u.equals(
                u.get(u.class("survarium.range.RangeSandbox")?, "_open")?,
                this,
            ))
        {
            u.send(
                u.get(u.class("survarium.range.RangeSandbox")?, "_open")?,
                "end",
                &[],
            )?;
        }
        u.set(u.class("survarium.range.RangeSandbox")?, "_open", this)?;
        u.send(this, "preview", &[])?;
        Ok(Undefined)
    }

    fn end(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.get(u.class("survarium.range.RangeSandbox")?, "_open")?,
            this,
        ) {
            return Ok(Undefined);
        }
        u.set(u.class("survarium.range.RangeSandbox")?, "_open", Null)?;
        if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("srp_range_preview_exit")],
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

    fn get_weapon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_weapon")?))))
    }

    fn get_owned(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_owned")?) as u32)))
    }

    fn held_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(if !u.at(u.get(this, "_held")?, slot)?.missing() {
            u.at(u.get(this, "_held")?, slot)?
        } else {
            Null
        })
    }

    fn dict_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));

        let item = u.send(this, "heldIn", &[slot])?;
        Ok(Number(f64::from(u.int(if !item.missing() {
            Number(f64::from(u.int(u.get(item, "dictId")?)))
        } else {
            Number(0.0)
        }))))
    }

    fn slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let out = u.list(&[]);
        {
            let iteration_values = u.get(this, "_held")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.send(out, "push", &[Number(f64::from(u.int(key)))])?;
            }
        }
        u.send(out, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        Ok(out)
    }

    fn put(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        let item = Value::arg(args, 1);
        if item.missing() {
            u.remove(u.get(this, "_held")?, slot)?;
        } else {
            if (u.equals(slot, Number(6.0))) && (u.send(this, "heldIn", &[slot])?.missing()) {
                u.set(this, "_side", Number(0.0))?;
            }
            u.put(u.get(this, "_held")?, slot, item)?;
        }
        u.send(this, "preview", &[])?;
        Ok(Undefined)
    }

    fn get_side(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_side")?))))
    }

    fn set_side(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_side", value)?;
        u.send(this, "preview", &[])?;
        Ok(Undefined)
    }

    fn get_rounds(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_rounds")
    }

    fn get_round(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_round")?))))
    }

    fn step_round(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let step = Number(f64::from(u.int(Value::arg(args, 0))));

        let count = Number(f64::from(u.int(u.path(this, &["_rounds", "length"])?)));
        if u.equals(count, Number(0.0)) {
            return Ok(Undefined);
        }
        let at = Number(f64::from(u.int(u.send(
            u.get(this, "_rounds")?,
            "indexOf",
            &[u.get(this, "_round")?],
        )?)));
        u.set(
            this,
            "_round",
            Number(f64::from(u.int(u.at(
                u.get(this, "_rounds")?,
                Number(
                    (u.number(u.plus(
                        Number((u.number(u.plus(at, step))) % (u.number(count))),
                        count,
                    ))) % (u.number(count)),
                ),
            )?))),
        )?;
        u.send(this, "preview", &[])?;
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_held",
            u.send(
                u.class("survarium.range.RangeSandbox")?,
                "copy",
                &[u.get(this, "_startHeld")?],
            )?,
        )?;
        u.set(this, "_side", u.get(this, "_startSide")?)?;
        u.set(this, "_round", u.get(this, "_startRound")?)?;
        if u.equals(
            u.get(u.class("survarium.range.RangeSandbox")?, "_open")?,
            this,
        ) {
            u.send(this, "preview", &[])?;
        }
        Ok(Undefined)
    }

    fn text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let parts = u.list(&[]);
        let mut slot = Number(f64::from(
            u.int(u.get(u.class("survarium.range.RangeSandbox")?, "PART_FIRST")?),
        ));
        while u.compare(
            slot,
            u.get(u.class("survarium.range.RangeSandbox")?, "PART_LAST")?,
            Comparison::LessEqual,
        ) {
            u.iteration()?;
            if !u.equals(u.send(this, "dictIn", &[slot])?, Number(0.0)) {
                u.send(parts, "push", &[u.send(this, "dictIn", &[slot])?])?;
            }
            slot = Number(f64::from(u.int(Number((u.number(slot)) + 1.0))));
        }
        let second = Number(f64::from(u.int(u.send(this, "dictIn", &[Number(6.0)])?)));
        Ok(u.coerce(
            u.plus(
                u.text("SR1;"),
                u.send(
                    u.list(&[
                        u.get(this, "_weapon")?,
                        u.get(this, "_owned")?,
                        u.send(
                            this,
                            "dictIn",
                            &[u.get(u.class("survarium.range.RangeSandbox")?, "SCOPE")?],
                        )?,
                        u.send(this, "dictIn", &[Number(4.0)])?,
                        u.send(this, "dictIn", &[Number(5.0)])?,
                        second,
                        if !u.equals(second, Number(0.0)) {
                            u.get(this, "_side")?
                        } else {
                            Number(0.0)
                        },
                        u.get(this, "_round")?,
                        u.send(parts, "join", &[u.text(",")])?,
                    ]),
                    "join",
                    &[u.text(";")],
                )?,
            ),
            Kind::String,
        ))
    }

    fn parts_mask(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut bit: Value;
        let known = u.send(
            u.class("survarium.range.RangeSandbox")?,
            "partSet",
            &[u.get(this, "_weapon")?],
        )?;
        let mut mask = Number(0.0);
        let mut slot = Number(f64::from(
            u.int(u.get(u.class("survarium.range.RangeSandbox")?, "PART_FIRST")?),
        ));
        while u.compare(
            slot,
            u.get(u.class("survarium.range.RangeSandbox")?, "PART_LAST")?,
            Comparison::LessEqual,
        ) {
            u.iteration()?;
            bit = Number(f64::from(u.int(u.send(
                known,
                "indexOf",
                &[u.send(this, "dictIn", &[slot])?],
            )?)));
            if ((!u.equals(u.send(this, "dictIn", &[slot])?, Number(0.0)))
                && (u.compare(bit, Number(0.0), Comparison::GreaterEqual)))
                && (u.compare(bit, Number(32.0), Comparison::Less))
            {
                mask = Number(f64::from(
                    u.int(Number(f64::from(
                        u.int(mask)
                            | u.int(Number(f64::from(
                                (u.int(Number(f64::from(u.int(Number(1.0)) as u32))))
                                    .wrapping_shl(u.int(bit) as u32),
                            ))),
                    ))) as u32,
                ));
            }
            slot = Number(f64::from(u.int(Number((u.number(slot)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(mask) as u32)))
    }

    fn preview(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.get(u.class("survarium.range.RangeSandbox")?, "_open")?,
            this,
        ) {
            return Ok(Undefined);
        }
        if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
            u.send(u.class("survarium.range.DeskMode")?, "preview", &[this])?;
            return Ok(Undefined);
        }
        let second = Number(f64::from(u.int(u.send(this, "dictIn", &[Number(6.0)])?)));
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("srp_range_preview"),
                    Number(f64::from(u.int(u.get(this, "_weapon")?) as u32)),
                    Number(f64::from(u.int(u.send(
                        this,
                        "dictIn",
                        &[u.get(u.class("survarium.range.RangeSandbox")?, "SCOPE")?],
                    )?) as u32)),
                    Number(f64::from(
                        u.int(u.send(this, "dictIn", &[Number(4.0)])?) as u32
                    )),
                    Number(f64::from(
                        u.int(u.send(this, "dictIn", &[Number(5.0)])?) as u32
                    )),
                    Number(f64::from(u.int(second) as u32)),
                    Number(f64::from(u.int(if !u.equals(second, Number(0.0)) {
                        u.get(this, "_side")?
                    } else {
                        Number(0.0)
                    }) as u32)),
                    u.send(this, "partsMask", &[])?,
                    u.get(this, "_owned")?,
                ],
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

    fn part_set(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut row: Value;
        let known = u.list(&[]);
        {
            let iteration_values = u.get(u.class("survarium.data.PartMods")?, "mods")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (u.equals(Number(f64::from(u.int(u.get(row, "gun")?))), weapon))
                    && (u.equals(
                        u.send(
                            known,
                            "indexOf",
                            &[Number(f64::from(u.int(u.get(row, "part")?)))],
                        )?,
                        Number(-1.0),
                    ))
                {
                    u.send(
                        known,
                        "push",
                        &[Number(f64::from(u.int(u.get(row, "part")?)))],
                    )?;
                }
            }
        }
        u.send(known, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        Ok(known)
    }

    fn desk_build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let second = Number(f64::from(u.int(u.send(this, "dictIn", &[Number(6.0)])?)));
        Ok(u.list(&[
            Number(f64::from(u.int(u.get(this, "_weapon")?) as u32)),
            Number(f64::from(u.int(u.send(
                this,
                "dictIn",
                &[u.get(u.class("survarium.range.RangeSandbox")?, "SCOPE")?],
            )?) as u32)),
            Number(f64::from(
                u.int(u.send(this, "dictIn", &[Number(4.0)])?) as u32
            )),
            Number(f64::from(
                u.int(u.send(this, "dictIn", &[Number(5.0)])?) as u32
            )),
            Number(f64::from(u.int(second) as u32)),
            Number(f64::from(u.int(if !u.equals(second, Number(0.0)) {
                u.get(this, "_side")?
            } else {
                Number(0.0)
            }) as u32)),
            u.send(this, "partsMask", &[])?,
            Number(f64::from(u.int(u.get(this, "_round")?) as u32)),
        ]))
    }

    fn copy(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let held = Value::arg(args, 0);

        let mut key: Value;
        let out = u.record(&[]);
        {
            let iteration_values = held;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if !u.at(held, key)?.missing() {
                    u.put(out, key, u.at(held, key)?)?;
                }
            }
        }
        Ok(out)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SCOPE", Number(3.0))?;
        u.set(this, "PART_FIRST", Number(7.0))?;
        u.set(this, "PART_LAST", Number(13.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));
        let owned = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let held = Value::arg(args, 2);
        let side = Number(f64::from(u.int(Value::arg(args, 3))));
        let rounds = Value::arg(args, 4);
        let mut round = Number(f64::from(u.int(Value::arg(args, 5))));
        u.base_init(this, "Object", &[])?;
        u.set(this, "_weapon", weapon)?;
        u.set(this, "_owned", owned)?;
        u.set(
            this,
            "_rounds",
            if !rounds.missing() {
                u.send(rounds, "concat", &[])?
            } else {
                u.list(&[])
            },
        )?;
        u.send(
            u.get(this, "_rounds")?,
            "sort",
            &[u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        if u.equals(
            u.send(u.get(this, "_rounds")?, "indexOf", &[round])?,
            Number(-1.0),
        ) {
            round = Number(f64::from(u.int(
                if u.compare(
                    u.path(this, &["_rounds", "length"])?,
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    Number(f64::from(
                        u.int(u.at(u.get(this, "_rounds")?, Number(0.0))?),
                    ))
                } else {
                    Number(0.0)
                },
            )));
        }
        u.set(
            this,
            "_startHeld",
            u.send(u.class("survarium.range.RangeSandbox")?, "copy", &[held])?,
        )?;
        u.set(this, "_startSide", side)?;
        u.set(this, "_startRound", round)?;
        u.send(this, "reset", &[])?;
        Ok(Undefined)
    }
}
