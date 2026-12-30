use super::*;

pub mod column_icon_41 {
    use super::*;
    pub const COLUMN_ICON_41: Panel = Panel {
        name: "vs_fla.columnIcon_41",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon1", Kind::Reference),
            Field("icon2", Kind::Reference),
            Field("icon3", Kind::Reference),
            Field("icon4", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "icon1")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "icon2")?, "gotoAndStop", &[Number(2.0)])?;
        u.send(u.get(this, "icon3")?, "gotoAndStop", &[Number(3.0)])?;
        u.send(u.get(this, "icon4")?, "gotoAndStop", &[Number(4.0)])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod drop_11 {
    use super::*;
    pub const DROP_11: Panel = Panel {
        name: "vs_fla.drop_11",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("itemSlot", Kind::Reference),
            Method("__setProp_itemSlot_drop", __set_prop_item_slot_drop),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_item_slot_drop(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "itemSlot")?,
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

        u.set(u.get(this, "itemSlot")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "itemSlot")?,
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_itemSlot_drop", &[])?;
        Ok(Undefined)
    }
}

pub mod loading_wheels_vs_47 {
    use super::*;
    pub const LOADING_WHEELS_VS_47: Panel = Panel {
        name: "vs_fla.LoadingWheelsVS_47",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("roll1", Kind::Reference),
            Field("roll2", Kind::Reference),
            Field("roll2Shadow", Kind::Reference),
            Field("roll1Shadow", Kind::Reference),
            Method("onRenderEnterFrame", on_render_enter_frame),
            Method("playAnimation", play_animation),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn on_render_enter_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let step = Number(f64::from(u.int(Number(8.0))));
        {
            let target_obj = u.get(this, "roll1")?;
            u.set(
                target_obj,
                "rotation",
                u.plus(u.get(target_obj, "rotation")?, step),
            )?
        };
        {
            let target_obj = u.get(this, "roll2")?;
            u.set(
                target_obj,
                "rotation",
                Number((u.number(u.get(target_obj, "rotation")?)) - (u.number(step))),
            )?
        };
        {
            let target_obj = u.get(this, "roll1Shadow")?;
            u.set(
                target_obj,
                "rotation",
                u.plus(u.get(target_obj, "rotation")?, step),
            )?
        };
        {
            let target_obj = u.get(this, "roll2Shadow")?;
            u.set(
                target_obj,
                "rotation",
                u.plus(u.get(target_obj, "rotation")?, step),
            )?
        };
        Ok(Undefined)
    }

    fn play_animation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let play = Flag(u.truth(Value::arg(args, 0)));
        if (u.truth(play))
            && (!(u.truth(u.send(
                this,
                "hasEventListener",
                &[u.get(u.class("Event")?, "ENTER_FRAME")?],
            )?)))
        {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onRenderEnterFrame")?,
                ],
            )?;
        } else if (!(u.truth(play)))
            && (u.truth(u.send(
                this,
                "hasEventListener",
                &[u.get(u.class("Event")?, "ENTER_FRAME")?],
            )?))
        {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onRenderEnterFrame")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "playAnimation", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod tree_39 {
    use super::*;
    pub const TREE_39: Panel = Panel {
        name: "vs_fla.tree_39",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod victory_5 {
    use super::*;
    pub const VICTORY_5: Panel = Panel {
        name: "vs_fla.victory_5",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("team2LastPlayers", Kind::Reference),
            Field("team1LastPlayers", Kind::Reference),
            Field("textScore", Kind::Reference),
            Field("textField", Kind::Reference),
            Method(
                "__setProp_team1LastPlayers_victory",
                __set_prop_team1_last_players_victory,
            ),
            Method(
                "__setProp_team2LastPlayers_victory",
                __set_prop_team2_last_players_victory,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_team1_last_players_victory(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team1LastPlayers")?,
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

        u.set(u.get(this, "team1LastPlayers")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "team1LastPlayers")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "team1LastPlayers")?, "maximum", Number(16.0))?;
        u.set(u.get(this, "team1LastPlayers")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "team1LastPlayers")?, "value", Number(0.0))?;
        u.set(u.get(this, "team1LastPlayers")?, "visible", Flag(false))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team1LastPlayers")?,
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

    fn __set_prop_team2_last_players_victory(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team2LastPlayers")?,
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

        u.set(u.get(this, "team2LastPlayers")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "team2LastPlayers")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "team2LastPlayers")?, "maximum", Number(16.0))?;
        u.set(u.get(this, "team2LastPlayers")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "team2LastPlayers")?, "value", Number(0.0))?;
        u.set(u.get(this, "team2LastPlayers")?, "visible", Flag(false))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team2LastPlayers")?,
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
        u.send(this, "stop", &[])?;
        u.send(
            u.get(this, "team1LastPlayers")?,
            "registerRenderer",
            &[u.class("WhiteDead")?],
        )?;
        u.send(
            u.get(this, "team2LastPlayers")?,
            "registerRenderer",
            &[u.class("RedDead")?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        u.send(this, "__setProp_team1LastPlayers_victory", &[])?;
        u.send(this, "__setProp_team2LastPlayers_victory", &[])?;
        Ok(Undefined)
    }
}
