use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "player_icons_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconControl", Kind::Reference),
            Field("movingLeft", Kind::Boolean),
            Field("lastPosY", Kind::Number),
            Field("objectsForced", Kind::Boolean),
            Field("enemiesShown", Kind::Boolean),
            Field("carriersShown", Kind::Boolean),
            Method("hide_interface", hide_interface),
            Method("force_interface_hidden", force_interface_hidden),
            Method("srp_show_enemies", srp_show_enemies),
            Method("srp_show_carriers", srp_show_carriers),
            Method("applyForced", apply_forced),
            Method("freeze_tag_markers", freeze_tag_markers),
            Method("create_player_icon", create_player_icon),
            Method("set_player_icon_name", set_player_icon_name),
            Method("set_player_icon_type", set_player_icon_type),
            Method("set_player_icon_container", set_player_icon_container),
            Method("set_player_icon_label", set_player_icon_label),
            Method("set_enemy_icon_ids", set_enemy_icon_ids),
            Method("set_player_icon_team", set_player_icon_team),
            Method("set_player_team", set_player_team),
            Method("set_player_icons_props", set_player_icons_props),
            Method("research_markers", research_markers),
            Method("set_player_icon_pos", set_player_icon_pos),
            Method("set_player_icon_rotation", set_player_icon_rotation),
            Method("set_player_icon_visible", set_player_icon_visible),
            Method("set_player_name_visible", set_player_name_visible),
            Method("set_player_icon_glow", set_player_icon_glow),
            Method("set_player_color", set_player_color),
            Method("set_player_icon_alpha", set_player_icon_alpha),
            Method("set_player_time_interval", set_player_time_interval),
            Method("getRandomData", get_random_data),
            Method("updateProps", update_props),
            Method("onStageClick", on_stage_click),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn hide_interface(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hidden = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(u.get(this, "objectsForced")?) {
            return Ok(Undefined);
        }
        u.set(this, "visible", Flag(!(u.truth(hidden))))?;
        Ok(Undefined)
    }

    fn force_interface_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let forced = Flag(u.truth(Value::arg(args, 0)));
        let faction_wars = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        if (u.truth(forced)) || (u.truth(u.get(this, "objectsForced")?)) {
            u.set(this, "visible", Flag(!(u.truth(faction_wars))))?;
        }
        u.set(this, "objectsForced", forced)?;
        u.send(this, "applyForced", &[])?;
        Ok(Undefined)
    }

    fn srp_show_enemies(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "enemiesShown", shown)?;
        u.send(this, "applyForced", &[])?;
        Ok(Undefined)
    }

    fn srp_show_carriers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "carriersShown", shown)?;
        u.send(this, "applyForced", &[])?;
        Ok(Undefined)
    }

    fn apply_forced(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "iconControl")?) {
            u.set(
                u.get(this, "iconControl")?,
                "enemiesShown",
                u.get(this, "enemiesShown")?,
            )?;
            u.set(
                u.get(this, "iconControl")?,
                "objectsHidden",
                u.get(this, "objectsForced")?,
            )?;
            u.set(
                u.get(this, "iconControl")?,
                "carriersShown",
                u.get(this, "carriersShown")?,
            )?;
        }
        Ok(Undefined)
    }

    fn freeze_tag_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "iconControl")?, "freezeMarkers", &[mask])?;
        Ok(Undefined)
    }

    fn create_player_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let kind = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let base_scale = Number(u.number(args.get(2).copied().unwrap_or(Number(1.0))));
        u.send(
            u.get(this, "iconControl")?,
            "create_player_icon",
            &[id, kind, base_scale],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let str = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_name",
            &[id, str],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let type_ = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_type",
            &[id, type_],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_container(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let container = Flag(u.truth(Value::arg(args, 1)));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_container",
            &[id, container],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_label",
            &[id, label],
        )?;
        Ok(Undefined)
    }

    fn set_enemy_icon_ids(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "iconControl")?, "set_enemy_icon_ids", &[value])?;
        Ok(Undefined)
    }

    fn set_player_icon_team(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let team = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_team",
            &[id, team],
        )?;
        Ok(Undefined)
    }

    fn set_player_team(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Value::arg(args, 0);
        u.send(u.get(this, "iconControl")?, "set_player_team", &[team])?;
        Ok(Undefined)
    }

    fn set_player_icons_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let icons = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, icons, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "iconControl")?,
                "set_player_icon_props",
                &[u.at(value, i)?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn research_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "iconControl")?, "research_markers", &[values])?;
        Ok(Undefined)
    }

    fn set_player_icon_pos(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let pos_x = Number(u.number(Value::arg(args, 1)));
        let pos_y = Number(u.number(Value::arg(args, 2)));
        let scale = Number(u.number(Value::arg(args, 3)));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_pos",
            &[id, pos_x, pos_y, scale],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_rotation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let rot = Number(u.number(Value::arg(args, 1)));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_rotation",
            &[id, rot],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bool = Flag(u.truth(Value::arg(args, 1)));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_visible",
            &[id, bool],
        )?;
        Ok(Undefined)
    }

    fn set_player_name_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bool = Flag(u.truth(Value::arg(args, 1)));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_name_visible",
            &[id, bool],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_glow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_glow",
            &[id, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn set_player_color(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let red = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let green = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let blue = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let alpha = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(255.0))) as u32,
        ));
        if ((u.equals(red, Number(255.0))) && (u.equals(green, Number(0.0))))
            && (u.equals(blue, Number(0.0)))
        {
            u.send(this, "set_player_icon_glow", &[id, Flag(true)])?;
        }
        u.send(
            u.get(this, "iconControl")?,
            "set_player_color",
            &[id, red, green, blue, alpha],
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_alpha(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let alpha = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_icon_alpha",
            &[id, alpha],
        )?;
        Ok(Undefined)
    }

    fn set_player_time_interval(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.get(this, "iconControl")?,
            "set_player_time_interval",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn get_random_data(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(f64::from(u.int(Value::arg(args, 2))));
        let y = Number(f64::from(u.int(Value::arg(args, 3))));
        Ok(u.record(&[
            ("id", id),
            ("name", name),
            (
                "x",
                u.plus(
                    x,
                    Number((u.number(u.send(u.class("Math")?, "random", &[])?)) * (99.0)),
                ),
            ),
            (
                "y",
                u.plus(
                    y,
                    Number((u.number(u.send(u.class("Math")?, "random", &[])?)) * (99.0)),
                ),
            ),
            ("z", Number(0.2)),
            ("visible", Flag(true)),
            ("modifier_visible", Flag(false)),
            ("name_visible", Flag(true)),
            ("rgb", Number(13434879.0)),
            ("a", Number(100.0)),
        ]))
    }

    fn update_props(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let arr = u.list(&[]);
        u.send(
            arr,
            "push",
            &[u.send(
                this,
                "getRandomData",
                &[Number(1.0), u.text("name_01"), Number(10.0), Number(10.0)],
            )?],
        )?;
        u.send(this, "set_player_icons_props", &[arr])?;
        Ok(Undefined)
    }

    fn on_stage_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateProps", &[])?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "iconControl",
            u.construct(u.class("survarium.controls.HUDIconLayer")?, &[])?,
        )?;
        u.send(
            u.get(this, "iconControl")?,
            "register_icon_renderer",
            &[Number(0.0), u.class("PlayerNameRenderer")?],
        )?;
        u.send(
            u.get(this, "iconControl")?,
            "register_icon_renderer",
            &[Number(1.0), u.class("MarkerRenderer")?],
        )?;
        u.send(
            u.class("survarium.controls.HUDMarker")?,
            "setLabelRendererClass",
            &[u.class("MarkerLabel")?],
        )?;
        u.send(this, "applyForced", &[])?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "iconControl")?, Number(0.0)],
        )?;
        u.set(this, "movingLeft", Flag(false))?;
        u.set(this, "lastPosY", Number(0.0))?;
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isGFxPlayer")?) {
            u.send(
                this,
                "create_player_icon",
                &[Number(2.0), Number(0.0), Number(0.5)],
            )?;
            u.send(
                this,
                "create_player_icon",
                &[Number(1.0), Number(1.0), Number(1.0)],
            )?;
            u.send(
                this,
                "create_player_icon",
                &[Number(3.0), Number(1.0), Number(1.0)],
            )?;
            u.send(
                this,
                "set_player_icon_pos",
                &[Number(2.0), Number(125.0), Number(125.0), Number(2.0)],
            )?;
            u.send(
                this,
                "set_player_icon_pos",
                &[Number(3.0), Number(125.0), Number(225.0), Number(2.0)],
            )?;
            u.send(
                this,
                "set_player_icon_pos",
                &[Number(1.0), Number(50.0), Number(125.0), Number(1.0)],
            )?;
            u.send(this, "set_player_icon_visible", &[Number(1.0), Flag(true)])?;
            u.send(this, "set_player_icon_visible", &[Number(3.0), Flag(true)])?;
            u.send(this, "set_player_icon_type", &[Number(1.0), Number(0.0)])?;
            u.send(this, "set_player_icon_type", &[Number(3.0), Number(0.0)])?;
            u.send(
                this,
                "set_player_color",
                &[
                    Number(1.0),
                    Number(255.0),
                    Number(0.0),
                    Number(0.0),
                    Number(255.0),
                ],
            )?;
            u.send(this, "set_player_icon_visible", &[Number(2.0), Flag(true)])?;
            u.send(this, "set_player_icon_type", &[Number(2.0), Number(0.0)])?;
            u.send(
                this,
                "set_player_color",
                &[
                    Number(2.0),
                    Number(255.0),
                    Number(0.0),
                    Number(0.0),
                    Number(255.0),
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onStageClick")?,
                ],
            )?;
        }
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

pub mod marker_green2_4 {
    use super::*;
    pub const MARKER_GREEN2_4: Panel = Panel {
        name: "player_icons_fla.MarkerGreen2_4",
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
