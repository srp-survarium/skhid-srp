use super::*;

pub mod artefact_minimap_point {
    use super::*;
    pub const ARTEFACT_MINIMAP_POINT: Panel = Panel {
        name: "survarium.controls.ArtefactMinimapPoint",
        base: "survarium.controls.MinimapObjectBasix",
        interfaces: &[],
        shared: &[Field("RADIUS", Kind::Number)],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RADIUS", Number(7.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.MinimapObjectBasix", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        let g = u.get(this, "graphics")?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.5)])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(
                    u.get(
                        u.class("survarium.controls.ArtefactMinimapPoint")?,
                        "RADIUS",
                    )?,
                    Number(2.0),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            u.class("survarium.modes.ArtefactHuntLook")?,
            "drawOrb",
            &[
                g,
                u.get(
                    u.class("survarium.controls.ArtefactMinimapPoint")?,
                    "RADIUS",
                )?,
                Flag(true),
            ],
        )?;
        u.set(
            this,
            "filters",
            u.list(&[u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "glow",
                &[Number(1.5)],
            )?]),
        )?;
        Ok(Undefined)
    }
}

pub mod capture_bar {
    use super::*;
    pub const CAPTURE_BAR: Panel = Panel {
        name: "survarium.controls.CaptureBar",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("pointer", Kind::Any),
            Field("body", Kind::Any),
            Field("good_mc", Kind::Any),
            Field("bad_mc", Kind::Any),
            Field("_percent", Kind::Int),
            Field("good", Kind::Any),
            Field("bad", Kind::Any),
            Write("percent", set_percent),
            Read("percent", get_percent),
            Method("swap", swap),
        ],
        start: None,
        create: Some(build),
    };

    fn set_percent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut v_value = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.compare(v_value, Number(0.0), Comparison::Less) {
            v_value = Number(0.0);
        }
        if u.compare(v_value, Number(100.0), Comparison::Greater) {
            v_value = Number(f64::from(u.int(Number(100.0))));
        }
        u.set(u.get(this, "bad")?, "y", Number(0.0))?;
        u.set(u.get(this, "good")?, "y", Number(0.0))?;
        u.set(u.get(this, "pointer")?, "y", Number(0.0))?;
        u.set(this, "_percent", v_value)?;
        u.set(u.get(this, "good")?, "x", Number(0.0))?;
        u.set(
            u.get(this, "good")?,
            "width",
            Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    (u.number(u.path(this, &["body", "width"])?)) - (2.0),
                )))) * ((u.number(v_value)) / (100.0)),
            )))),
        )?;
        u.set(
            u.get(this, "bad")?,
            "width",
            Number(
                ((u.number(u.path(this, &["body", "width"])?))
                    - (u.number(u.path(this, &["good", "width"])?)))
                    - (2.0),
            ),
        )?;
        u.set(
            u.get(this, "bad")?,
            "x",
            Number(f64::from(u.int(u.path(this, &["good", "width"])?))),
        )?;
        u.set(
            u.get(this, "pointer")?,
            "x",
            Number(f64::from(u.int(Number(
                (u.number(u.path(this, &["bad", "x"])?))
                    - ((u.number(u.path(this, &["pointer", "width"])?)) / (2.0)),
            )))),
        )?;
        Ok(Undefined)
    }

    fn get_percent(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_percent")?))))
    }

    fn swap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_temp = u.get(this, "bad")?;
        u.set(this, "bad", u.get(this, "good")?)?;
        u.set(this, "good", v_temp)?;
        u.set(this, "percent", u.get(this, "_percent")?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_percent", Number(50.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(
            this,
            "good",
            u.send(this, "getChildByName", &[u.text("good_mc")])?,
        )?;
        u.set(
            this,
            "bad",
            u.send(this, "getChildByName", &[u.text("bad_mc")])?,
        )?;
        Ok(Undefined)
    }
}

pub mod carry_ring {
    use super::*;
    pub const CARRY_RING: Panel = Panel {
        name: "survarium.controls.CarryRing",
        base: "Shape",
        interfaces: &[],
        shared: &[Field("RADIUS", Kind::Number), Method("update", update)],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn update(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dot = Value::arg(args, 0);
        let mut ring = Value::arg(args, 1);
        let on = Flag(u.truth(Value::arg(args, 2)));

        let mut child: Value;

        if (!ring.missing()) && (u.equals(u.get(ring, "parent")?, dot)) {
            if u.truth(on) {
                return Ok(ring);
            }
            u.send(dot, "removeChild", &[ring])?;
        }
        if !(u.truth(on)) {
            return Ok(Null);
        }
        let mut drawn = u.construct(u.class("Rectangle")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(dot, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(dot, "getChildAt", &[i])?;
            if (!(u.is(child, u.class("TextField")?))) && (u.truth(u.get(child, "visible")?)) {
                drawn = u.send(drawn, "union", &[u.send(child, "getBounds", &[dot])?])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        ring = u.construct(u.class("survarium.controls.CarryRing")?, &[])?;
        u.set(
            ring,
            "x",
            if u.compare(u.get(drawn, "width")?, Number(0.0), Comparison::Greater) {
                u.plus(
                    u.get(drawn, "x")?,
                    Number((u.number(u.get(drawn, "width")?)) / (2.0)),
                )
            } else {
                Number(0.0)
            },
        )?;
        u.set(
            ring,
            "y",
            if u.compare(u.get(drawn, "height")?, Number(0.0), Comparison::Greater) {
                u.plus(
                    u.get(drawn, "y")?,
                    Number((u.number(u.get(drawn, "height")?)) / (2.0)),
                )
            } else {
                Number(0.0)
            },
        )?;
        u.send(dot, "addChild", &[ring])?;
        Ok(ring)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RADIUS", Number(8.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Shape", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(2.0), Number(16049826.0), Number(1.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.controls.CarryRing")?, "RADIUS")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "lineStyle", &[])?;
        u.set(
            this,
            "filters",
            u.list(&[u.send(u.class("survarium.modes.ArtefactHuntLook")?, "glow", &[])?]),
        )?;
        Ok(Undefined)
    }
}

pub mod combat_log_item {
    use super::*;
    pub const COMBAT_LOG_ITEM: Panel = Panel {
        name: "survarium.controls.CombatLogItem",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("WALL", Kind::Reference),
            Field("RICOCHET", Kind::Reference),
            Field("PAIN", Kind::Reference),
            Field("_moreWeapons", Kind::Reference),
            Field("BATTERY_ICON", Kind::Int),
            Method("moreWeapon", more_weapon),
        ],
        instance: &[
            Field("_data", Kind::Reference),
            Field("_states", Kind::Reference),
            Field("_colorCode", Kind::Reference),
            Field("_wallIcon", Kind::Reference),
            Field("_ricochetIcon", Kind::Reference),
            Field("_painIcon", Kind::Reference),
            Field("_weaponIcon", Kind::Reference),
            Field("who_name", Kind::Reference),
            Field("victim_name", Kind::Reference),
            Field("object_icon", Kind::Reference),
            Field("extra_icon", Kind::Reference),
            Field("mastery_icon", Kind::Reference),
            Field("spongeIcon", Kind::Reference),
            Method("setData", set_data),
            Read("weaponMark", get_weapon_mark),
            Method("showIcon", show_icon),
            Method("placeIcon", place_icon),
            Method("makeLayout", make_layout),
            Method("showSpongeIcon", show_sponge_icon),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);

        u.set(this, "_data", data)?;
        let v_action_id = Number(f64::from(u.int(u.get(data, "action_id")?) as u32));
        let ll = u.at(u.get(this, "_states")?, v_action_id)?;
        u.send(this, "gotoAndStop", &[ll])?;
        if u.truth(u.get(this, "who_name")?) {
            u.set(
                u.get(this, "who_name")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
        }
        if u.truth(u.get(this, "victim_name")?) {
            u.set(
                u.get(this, "victim_name")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
        }
        u.set(u.get(this, "who_name")?, "text", u.get(data, "who_name")?)?;
        let mut weapon = Null;
        if u.truth(u.get(this, "object_icon")?) {
            u.send(
                u.get(this, "object_icon")?,
                "gotoAndStop",
                &[u.plus(u.get(data, "object_icon")?, Number(1.0))],
            )?;
            if u.equals(v_action_id, Number(1.0)) {
                weapon = if u.compare(
                    u.get(data, "object_icon")?,
                    u.path(this, &["object_icon", "totalFrames"])?,
                    Comparison::GreaterEqual,
                ) {
                    u.send(
                        u.class("survarium.controls.CombatLogItem")?,
                        "moreWeapon",
                        &[u.get(data, "object_icon")?],
                    )?
                } else {
                    Null
                };
            }
            u.set(
                u.get(this, "object_icon")?,
                "visible",
                Flag(weapon.missing()),
            )?;
            u.send(
                this,
                "showSpongeIcon",
                &[Flag(u.equals(u.get(data, "object_icon")?, Number(17.0)))],
            )?;
        }
        u.set(u.get(this, "_weaponIcon")?, "bitmapData", weapon)?;
        u.send(
            this,
            "showIcon",
            &[u.get(this, "_weaponIcon")?, Flag(!weapon.missing())],
        )?;
        if u.equals(v_action_id, Number(1.0)) {
            u.set(
                u.get(this, "victim_name")?,
                "text",
                u.get(data, "victim_name")?,
            )?;
        }
        let death = Flag(u.truth({
            let test = Flag(u.equals(v_action_id, Number(1.0)));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(v_action_id, Number(2.0)))
            }
        }));
        if u.truth(death) {
            u.send(
                u.get(this, "extra_icon")?,
                "gotoAndStop",
                &[u.plus(u.get(data, "extra_icon")?, Number(1.0))],
            )?;
            u.send(
                u.get(this, "mastery_icon")?,
                "gotoAndStop",
                &[u.get(data, "mastery_icon")?],
            )?;
        }
        u.send(
            this,
            "showIcon",
            &[u.get(this, "_wallIcon")?, {
                let test = death;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(data, "penetration_icon")?, Number(1.0)))
                }
            }],
        )?;
        u.send(
            this,
            "showIcon",
            &[u.get(this, "_ricochetIcon")?, {
                let test = death;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(data, "ricochet_icon")?, Number(1.0)))
                }
            }],
        )?;
        u.send(
            this,
            "showIcon",
            &[u.get(this, "_painIcon")?, {
                let test = death;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(data, "pain_icon")?, Number(1.0)))
                }
            }],
        )?;
        u.send(this, "makeLayout", &[])?;
        Ok(Undefined)
    }

    fn more_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut made: Value;
        let mut name = Null;
        if !(u.has(icon, u.get(this, "_moreWeapons")?)) {
            made = Null;
            match (|| -> Reply<Option<Value>> {
                name = u.coerce(
                    if u.equals(icon, u.get(this, "BATTERY_ICON")?) {
                        u.text("CombatLogBatteryIcon")
                    } else {
                        u.plus(u.text("CombatLogWeapon"), icon)
                    },
                    Kind::String,
                );
                made = u.cast(
                    u.construct(
                        u.cast(u.builtin(Builtin::Definition, &[name])?, u.class("Class")?),
                        &[],
                    )?,
                    u.class("BitmapData")?,
                );
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {
                    made = Null;
                }
            }

            u.put(u.get(this, "_moreWeapons")?, icon, made)?;
        }
        u.at(u.get(this, "_moreWeapons")?, icon)
    }

    fn get_weapon_mark(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if u.equals(u.path(this, &["_weaponIcon", "parent"])?, this) {
                u.get(this, "_weaponIcon")?
            } else {
                u.get(this, "object_icon")?
            },
        )
    }

    fn show_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon = Value::arg(args, 0);
        let shown = Flag(u.truth(Value::arg(args, 1)));
        if (u.truth(shown)) && (!u.equals(u.get(icon, "parent")?, this)) {
            u.send(this, "addChild", &[icon])?;
        } else if (!(u.truth(shown))) && (u.equals(u.get(icon, "parent")?, this)) {
            u.send(this, "removeChild", &[icon])?;
        }
        Ok(Undefined)
    }

    fn place_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon = Value::arg(args, 0);
        let x = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let dx = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        if !u.equals(u.get(icon, "parent")?, this) {
            return Ok(Number(f64::from(u.int(x) as u32)));
        }
        let mark = if !u.get(this, "weaponMark")?.missing() {
            u.get(this, "weaponMark")?
        } else {
            u.get(this, "extra_icon")?
        };
        u.set(icon, "x", x)?;
        u.set(
            icon,
            "y",
            if mark.missing() {
                Number(0.0)
            } else {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        Number(f64::from(u.int(u.plus(
                            u.get(mark, "y")?,
                            Number(
                                ((u.number(u.get(mark, "height")?))
                                    - (u.number(u.get(icon, "height")?)))
                                    / (2.0),
                            ),
                        )))),
                    ],
                )?
            },
        )?;
        Ok(Number(f64::from(
            u.int(u.add(&[x, u.get(icon, "width")?, dx])) as u32,
        )))
    }

    fn make_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let dx = Number(f64::from(u.int(Number(5.0)) as u32));
        u.set(
            u.get(this, "who_name")?,
            "textColor",
            u.at(
                u.get(this, "_colorCode")?,
                u.path(this, &["_data", "who_team"])?,
            )?,
        )?;
        let mut x = Number(f64::from(u.int(u.add(&[
            u.path(this, &["who_name", "x"])?,
            u.path(this, &["who_name", "width"])?,
            dx,
        ])) as u32));
        if !u.get(this, "object_icon")?.missing() {
            u.set(u.get(this, "object_icon")?, "x", x)?;
        }
        if u.equals(u.path(this, &["_weaponIcon", "parent"])?, this) {
            u.set(u.get(this, "_weaponIcon")?, "x", x)?;
            u.set(
                u.get(this, "_weaponIcon")?,
                "y",
                u.plus(
                    u.path(this, &["object_icon", "y"])?,
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            Number(f64::from(u.int(Number(
                                ((25.0) - (u.number(u.path(this, &["_weaponIcon", "height"])?)))
                                    / (2.0),
                            )))),
                        ],
                    )?,
                ),
            )?;
        }
        if !u.get(this, "weaponMark")?.missing() {
            x = Number(f64::from(
                u.int(u.plus(x, u.plus(u.path(this, &["weaponMark", "width"])?, dx))) as u32,
            ));
        }
        x = Number(f64::from(u.int(u.send(
            this,
            "placeIcon",
            &[u.get(this, "_wallIcon")?, x, dx],
        )?) as u32));
        x = Number(f64::from(u.int(u.send(
            this,
            "placeIcon",
            &[u.get(this, "_ricochetIcon")?, x, dx],
        )?) as u32));
        x = Number(f64::from(u.int(u.send(
            this,
            "placeIcon",
            &[u.get(this, "_painIcon")?, x, dx],
        )?) as u32));
        if (!u.equals(u.path(this, &["_data", "extra_icon"])?, Number(0.0)))
            && (u.truth(u.get(this, "extra_icon")?))
        {
            u.set(u.get(this, "extra_icon")?, "x", x)?;
            x = Number(f64::from(
                u.int(u.plus(x, u.plus(u.path(this, &["extra_icon", "width"])?, dx))) as u32,
            ));
        }
        if u.equals(u.path(this, &["_data", "action_id"])?, Number(1.0)) {
            u.set(
                u.get(this, "victim_name")?,
                "textColor",
                u.at(
                    u.get(this, "_colorCode")?,
                    u.path(this, &["_data", "victim_team"])?,
                )?,
            )?;
            u.set(u.get(this, "victim_name")?, "x", x)?;
            x = Number(f64::from(
                u.int(u.plus(x, u.plus(u.path(this, &["victim_name", "width"])?, dx))) as u32,
            ));
        }
        if (!u.equals(u.path(this, &["_data", "mastery_icon"])?, Number(0.0)))
            && (u.truth(u.get(this, "mastery_icon")?))
        {
            u.set(u.get(this, "mastery_icon")?, "x", x)?;
            _ = Number(f64::from(
                u.int(u.plus(x, u.plus(u.path(this, &["mastery_icon", "width"])?, dx))) as u32,
            ));
        }
        u.set(
            this,
            "x",
            Number((190.0) - (u.number(u.get(this, "width")?))),
        )?;
        Ok(Undefined)
    }

    fn show_sponge_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(shown) {
            if u.get(this, "spongeIcon")?.missing() {
                u.set(
                    this,
                    "spongeIcon",
                    u.construct(u.class("survarium.controls.SpongeLogIcon")?, &[])?,
                )?;
            }
            if !u.equals(
                u.path(this, &["spongeIcon", "parent"])?,
                u.get(this, "object_icon")?,
            ) {
                u.send(
                    u.get(this, "object_icon")?,
                    "addChild",
                    &[u.get(this, "spongeIcon")?],
                )?;
            }
        } else if (!u.get(this, "spongeIcon")?.missing())
            && (!u.path(this, &["spongeIcon", "parent"])?.missing())
        {
            u.send(
                u.path(this, &["spongeIcon", "parent"])?,
                "removeChild",
                &[u.get(this, "spongeIcon")?],
            )?;
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.plus(u.text("[CombatLogLayout "), u.text("]")),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "WALL",
            u.construct(u.class("CombatLogWallIcon")?, &[])?,
        )?;
        u.set(
            this,
            "RICOCHET",
            u.construct(u.class("CombatLogRicochetIcon")?, &[])?,
        )?;
        u.set(
            this,
            "PAIN",
            u.construct(u.class("CombatLogPainIcon")?, &[])?,
        )?;
        u.set(this, "_moreWeapons", u.record(&[]))?;
        u.set(this, "BATTERY_ICON", Number(200.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_states",
            u.list(&[
                u.text(""),
                u.text("kill"),
                u.text("suicide"),
                u.text("found"),
                u.text("lost"),
                u.text("bring"),
            ]),
        )?;
        u.set(
            this,
            "_colorCode",
            u.list(&[
                u.get(u.class("survarium.constants.Colors")?, "OTHER_PLAYER")?,
                u.get(u.class("survarium.constants.Colors")?, "ENEMY")?,
                u.get(u.class("survarium.constants.Colors")?, "PLAYER")?,
            ]),
        )?;
        u.set(
            this,
            "_wallIcon",
            u.construct(
                u.class("Bitmap")?,
                &[
                    u.get(u.class("survarium.controls.CombatLogItem")?, "WALL")?,
                    u.get(u.class("PixelSnapping")?, "ALWAYS")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_ricochetIcon",
            u.construct(
                u.class("Bitmap")?,
                &[
                    u.get(u.class("survarium.controls.CombatLogItem")?, "RICOCHET")?,
                    u.get(u.class("PixelSnapping")?, "ALWAYS")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_painIcon",
            u.construct(
                u.class("Bitmap")?,
                &[
                    u.get(u.class("survarium.controls.CombatLogItem")?, "PAIN")?,
                    u.get(u.class("PixelSnapping")?, "ALWAYS")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_weaponIcon",
            u.construct(
                u.class("Bitmap")?,
                &[Null, u.get(u.class("PixelSnapping")?, "ALWAYS")?],
            )?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(
            u.get(this, "who_name")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "victim_name")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        Ok(Undefined)
    }
}

pub mod combat_log_list {
    use super::*;
    pub const COMBAT_LOG_LIST: Panel = Panel {
        name: "survarium.controls.CombatLogList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_renderers", Kind::Reference),
            Field("_itemHeight", Kind::Uint),
            Read("width", get_width),
            Method("clear", clear),
            Method("addItem", add_item),
            Method("delItem", del_item),
            Method("toString", to_string),
            Method("validateRenderers", validate_renderers),
        ],
        start: None,
        create: Some(build),
    };

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(200.0))
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        while u.truth(u.path(this, &["_renderers", "length"])?) {
            u.iteration()?;
            u.send(this, "delItem", &[])?;
        }
        Ok(Undefined)
    }

    fn add_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let item_renderer = u.construct(u.class("SrvCombatLogRenderer")?, &[])?;
        match (|| -> Reply<Option<Value>> {
            u.send(item_renderer, "setData", &[item, this])?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {
                u.send(item_renderer, "clearEvents", &[])?;
                return Err(Fault::Rejected);
            }
        }

        u.send(u.get(this, "_renderers")?, "push", &[item_renderer])?;
        u.send(this, "addChild", &[item_renderer])?;
        u.send(this, "validateRenderers", &[])?;
        Ok(Undefined)
    }

    fn del_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let i = Number(0.0);
        if !(u.truth(u.at(u.get(this, "_renderers")?, i)?)) {
            return Ok(Undefined);
        }
        u.send(u.at(u.get(this, "_renderers")?, i)?, "clearEvents", &[])?;
        u.send(this, "removeChild", &[u.at(u.get(this, "_renderers")?, i)?])?;
        u.send(u.get(this, "_renderers")?, "splice", &[i, Number(1.0)])?;
        u.send(this, "validateRenderers", &[])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CombatLogList "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn validate_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut l = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let h = Number(u.number(u.get(this, "_itemHeight")?));
        let available_height = Number(f64::from(u.int(u.get(this, "height")?) as u32));
        let total_items = Number(f64::from(
            u.int(Number((u.number(available_height)) / (u.number(h)))) as u32,
        ));
        if u.compare(l, total_items, Comparison::Greater) {
            u.send(this, "delItem", &[])?;
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
        } else {
            _ = Number(((u.number(total_items)) - (u.number(l))) * (u.number(h)));
        }
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_renderers")?, i)?;
            u.set(renderer, "x", Number(0.0))?;
            u.set(renderer, "y", Number((u.number(i)) * (u.number(h))))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_renderers", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_itemHeight", Number(30.0))?;
        u.base_init(this, "MovieClip", &[])?;
        Ok(Undefined)
    }
}

pub mod combat_log_renderer {
    use super::*;
    pub const COMBAT_LOG_RENDERER: Panel = Panel {
        name: "survarium.controls.CombatLogRenderer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_data", Kind::Reference),
            Field("_owner", Kind::Reference),
            Field("logItem", Kind::Reference),
            Method("setData", set_data),
            Method("_handleEvent", _handle_event),
            Method("clearEvents", clear_events),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        let owner0 = Value::arg(args, 1);
        u.set(this, "_data", data)?;
        u.set(this, "_owner", owner0)?;
        u.send(u.get(this, "logItem")?, "setData", &[data])?;
        Ok(Undefined)
    }

    fn _handle_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "currentFrame")?, u.get(this, "totalFrames")?) {
            u.send(u.get(this, "_owner")?, "delItem", &[])?;
        }
        Ok(Undefined)
    }

    fn clear_events(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "_handleEvent")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.plus(u.text("[CombatLogItem "), u.text("]")), Kind::String))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "_handleEvent")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod critical_indicator {
    use super::*;
    pub const CRITICAL_INDICATOR: Panel = Panel {
        name: "survarium.controls.CriticalIndicator",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("rHand", Kind::Reference),
            Field("lHand", Kind::Reference),
            Field("rLeg", Kind::Reference),
            Field("lLeg", Kind::Reference),
            Field("head", Kind::Reference),
            Field("body", Kind::Reference),
            Field("radInd", Kind::Reference),
            Field("toxInd", Kind::Reference),
            Field("bleedInd", Kind::Reference),
            Field("tempTx", Kind::Reference),
            Field("_bodyParts", Kind::Reference),
            Field("_bodyStats", Kind::Reference),
            Field("_critCount", Kind::Uint),
            Field("_radiationFramesCount", Kind::Uint),
            Field("_toxicFramesCount", Kind::Uint),
            Field("_bleedFramesCount", Kind::Uint),
            Method("setRadiation", set_radiation),
            Method("setToxic", set_toxic),
            Method("setBleeding", set_bleeding),
            Method("partHP", part_hp),
            Method("getColor", get_color),
            Method("crit", crit),
            Method("heal", heal),
            Method("showCrit", show_crit),
            Method("hideCrit", hide_crit),
        ],
        start: None,
        create: Some(build),
    };

    fn set_radiation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "radInd")?,
            "visible",
            Flag(!u.equals(vv, Number(0.0))),
        )?;
        Ok(Undefined)
    }

    fn set_toxic(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "toxInd")?,
            "visible",
            Flag(!u.equals(vv, Number(0.0))),
        )?;
        Ok(Undefined)
    }

    fn set_bleeding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "bleedInd")?,
            "visible",
            Flag(!u.equals(vv, Number(0.0))),
        )?;
        Ok(Undefined)
    }

    fn part_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));
        let break_point = Number(u.number(Value::arg(args, 2)));

        let part_renderer = u.at(this, u.at(u.get(this, "_bodyParts")?, part_id)?)?;
        if !(u.truth(part_renderer)) {
            u.set(
                u.get(this, "tempTx")?,
                "text",
                u.plus(u.text("wrongPartId:: "), u.string(part_id)),
            )?;
            return Ok(Undefined);
        }
        u.put(u.get(this, "_bodyStats")?, part_id, value)?;
        let green_limit = Number(f64::from(u.int(Number(180.0)) as u32));
        let green = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(((u.number(value)) / (u.number(break_point))) * (u.number(green_limit))),
                green_limit,
            ],
        )?));
        let color_transform = u.path(part_renderer, &["transform", "colorTransform"])?;
        u.set(
            color_transform,
            "color",
            u.send(this, "getColor", &[Number(255.0), green, Number(0.0)])?,
        )?;
        if u.compare(value, break_point, Comparison::Less) {
            u.set(color_transform, "alphaMultiplier", Number(0.5))?;
        } else {
            u.set(
                color_transform,
                "alphaMultiplier",
                Number((0.5) * (((1.0) - (u.number(value))) / ((1.0) - (u.number(break_point))))),
            )?;
        }
        u.set(
            u.get(part_renderer, "transform")?,
            "colorTransform",
            color_transform,
        )?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_bodyStats", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if !u.equals(u.at(u.get(this, "_bodyStats")?, i)?, Number(1.0)) {
                if u.equals(u.get(this, "_critCount")?, Number(0.0)) {
                    u.set(this, "visible", Flag(true))?;
                    u.set(this, "_critCount", Number(1.0))?;
                }
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.equals(u.get(this, "_critCount")?, Number(1.0)) {
            u.set(this, "visible", Flag(false))?;
            u.set(this, "_critCount", Number(0.0))?;
        }
        Ok(Undefined)
    }

    fn get_color(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let r = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let g = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let b = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let color = Number(f64::from(u.int(Number(f64::from(
            u.int(Number(f64::from(
                u.int(Number(f64::from((u.int(r)).wrapping_shl(16_i32 as u32))))
                    | u.int(Number(f64::from((u.int(g)).wrapping_shl(8_i32 as u32)))),
            ))) | u.int(b),
        ))) as u32));
        Ok(Number(f64::from(u.int(color) as u32)))
    }

    fn crit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let mut new_value = Number(f64::NAN);
        if u.equals(value, Number(0.0)) {
            new_value = Number(1.0);
        } else if u.equals(value, Number(1.0)) {
            new_value = Number(0.4);
        } else if u.equals(value, Number(2.0)) {
            new_value = Number(0.0);
        }
        u.send(this, "partHP", &[part_id, new_value, Number(0.5)])?;
        Ok(Undefined)
    }

    fn heal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.equals(u.at(u.get(this, "_bodyStats")?, part_id)?, Flag(false)) {
            return Ok(Undefined);
        }
        u.put(u.get(this, "_bodyStats")?, part_id, Flag(false))?;
        u.send(
            u.at(this, u.at(u.get(this, "_bodyParts")?, part_id)?)?,
            "gotoAndPlay",
            &[u.text("off")],
        )?;
        Ok(Undefined)
    }

    fn show_crit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "_critCount")?, Number(0.0)) {
            u.send(this, "gotoAndPlay", &[u.text("on")])?;
        }
        u.set(
            this,
            "_critCount",
            Number((u.number(u.get(this, "_critCount")?)) + 1.0),
        )?;
        Ok(Undefined)
    }

    fn hide_crit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_critCount",
            Number((u.number(u.get(this, "_critCount")?)) - 1.0),
        )?;
        if u.equals(u.get(this, "_critCount")?, Number(0.0)) {
            u.send(this, "gotoAndPlay", &[u.text("off")])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut part_renderer: Value;
        let mut red_mc: Value;
        let mut yellow_mc: Value;
        u.set(
            this,
            "_bodyParts",
            u.list(&[
                u.text(""),
                u.text("lHand"),
                u.text("rHand"),
                u.text("lLeg"),
                u.text("rLeg"),
                u.text("head"),
                u.text("body"),
            ]),
        )?;
        u.set(
            this,
            "_bodyStats",
            u.list(&[
                Number(1.0),
                Number(1.0),
                Number(1.0),
                Number(1.0),
                Number(1.0),
                Number(1.0),
                Number(1.0),
            ]),
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "stop", &[])?;
        u.set(
            this,
            "_radiationFramesCount",
            u.path(this, &["radInd", "totalFrames"])?,
        )?;
        u.set(
            this,
            "_toxicFramesCount",
            u.path(this, &["toxInd", "totalFrames"])?,
        )?;
        u.set(
            this,
            "_bleedFramesCount",
            u.path(this, &["bleedInd", "totalFrames"])?,
        )?;
        u.send(u.get(this, "head")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "body")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "rHand")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "lHand")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "rLeg")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(u.get(this, "lLeg")?, "gotoAndStop", &[Number(1.0)])?;
        u.set(this, "visible", Flag(false))?;
        u.set(
            u.get(this, "radInd")?,
            "visible",
            u.set(
                u.get(this, "toxInd")?,
                "visible",
                u.set(u.get(this, "bleedInd")?, "visible", Flag(false))?,
            )?,
        )?;
        let mut i = Number(f64::from(u.int(Number(1.0)) as u32));
        while u.compare(
            i,
            u.path(this, &["_bodyParts", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            part_renderer = u.at(this, u.at(u.get(this, "_bodyParts")?, i)?)?;
            red_mc = u.get(part_renderer, "mc_red")?;
            yellow_mc = u.get(part_renderer, "mc_yellow")?;
            if (u.truth(red_mc)) && (u.truth(yellow_mc)) {
                u.set(red_mc, "alpha", Number(0.0))?;
                u.set(yellow_mc, "alpha", Number(0.0))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }
}

pub mod crosshair {
    use super::*;
    pub const CROSSHAIR: Panel = Panel {
        name: "survarium.controls.Crosshair",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("HIT_MARKERS_ALL", Kind::Uint),
            Field("HIT_MARKERS_KILL_ONLY", Kind::Uint),
            Field("HIT_MARKERS_HIDDEN", Kind::Uint),
        ],
        instance: &[
            Field("_hit", Kind::Reference),
            Field("_framesCount", Kind::Uint),
            Field("_fov", Kind::Uint),
            Field("_hrez", Kind::Uint),
            Field("_timeOut", Kind::Int),
            Field("_ignoreNewValues", Kind::Boolean),
            Field("_maxDisp", Kind::Number),
            Field("_hitMarkers", Kind::Uint),
            Field("_crosshairRequested", Kind::Boolean),
            Field("_crosshairHidden", Kind::Boolean),
            Field("crosshair_mc", Kind::Reference),
            Field("damage1", Kind::Reference),
            Field("damage2", Kind::Reference),
            Field("damage3", Kind::Reference),
            Field("damage4", Kind::Reference),
            Field("bars", Kind::Reference),
            Method("calculateMaxDisp", calculate_max_disp),
            Method("resetVideoOptions", reset_video_options),
            Method("setCrosshair", set_crosshair),
            Method("setCrosshairVisible", set_crosshair_visible),
            Write("crosshairHidden", set_crosshair_hidden),
            Method("updateCrosshairVisibility", update_crosshair_visibility),
            Write("hitMarkers", set_hit_markers),
            Read("hitMarkers", get_hit_markers),
            Method("setDamage", set_damage),
            Method("playBarsHide", play_bars_hide),
            Method("onBarsAnimationComplete", on_bars_animation_complete),
            Method("hitEnemy", hit_enemy),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn calculate_max_disp(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_maxDisp",
            Number(
                (u.number(u.get(this, "_fov")?)) * ((400.0) / (u.number(u.get(this, "_hrez")?))),
            ),
        )?;
        Ok(Undefined)
    }

    fn reset_video_options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fov = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let hrez = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(this, "_fov", fov)?;
        u.set(this, "_hrez", hrez)?;
        u.send(this, "calculateMaxDisp", &[])?;
        Ok(Undefined)
    }

    fn set_crosshair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let disp = Number(u.number(Value::arg(args, 0)));

        let cdisp =
            Number(u.number(u.send(u.class("Math")?, "min", &[disp, u.get(this, "_maxDisp")?])?));
        let frame = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "_framesCount")?))
                    * ((u.number(cdisp)) / (u.number(u.get(this, "_maxDisp")?))),
            )],
        )?)));
        u.send(u.get(this, "crosshair_mc")?, "gotoAndStop", &[frame])?;
        Ok(Undefined)
    }

    fn set_crosshair_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_crosshairRequested", shown)?;
        u.send(this, "updateCrosshairVisibility", &[])?;
        Ok(Undefined)
    }

    fn set_crosshair_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hidden = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_crosshairHidden", hidden)?;
        u.send(this, "updateCrosshairVisibility", &[])?;
        Ok(Undefined)
    }

    fn update_crosshair_visibility(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "crosshair_mc")?, "visible", {
            let test = u.get(this, "_crosshairRequested")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_crosshairHidden")?)))
            }
        })?;
        Ok(Undefined)
    }

    fn set_hit_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut choice0 = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if (!u.equals(
            choice0,
            u.get(
                u.class("survarium.controls.Crosshair")?,
                "HIT_MARKERS_KILL_ONLY",
            )?,
        )) && (!u.equals(
            choice0,
            u.get(
                u.class("survarium.controls.Crosshair")?,
                "HIT_MARKERS_HIDDEN",
            )?,
        )) {
            choice0 = Number(f64::from(
                u.int(u.get(u.class("survarium.controls.Crosshair")?, "HIT_MARKERS_ALL")?) as u32,
            ));
        }
        if !u.equals(choice0, u.get(this, "_hitMarkers")?) {
            u.set(this, "_ignoreNewValues", Flag(false))?;
            u.send(
                this,
                "setDamage",
                &[Number(0.0), Number(0.0), Flag(false), Flag(false)],
            )?;
        }
        u.set(this, "_hitMarkers", choice0)?;
        Ok(Undefined)
    }

    fn get_hit_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_hitMarkers")?) as u32)))
    }

    fn set_damage_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.compare(
            u.get(value, "currentFrame")?,
            Number(1.0),
            Comparison::Greater,
        ) {
            u.send(u.get(value, "part_1")?, "gotoAndStop", &[Number(1.0)])?;
        }
        if u.compare(
            u.get(value, "currentFrame")?,
            Number(2.0),
            Comparison::Greater,
        ) {
            u.send(u.get(value, "part_2")?, "gotoAndStop", &[Number(1.0)])?;
        }
        if u.compare(
            u.get(value, "currentFrame")?,
            Number(3.0),
            Comparison::Greater,
        ) {
            u.send(u.get(value, "part_3")?, "gotoAndStop", &[Number(1.0)])?;
        }
        Ok(Undefined)
    }

    fn set_damage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let value = Number(u.number(Value::arg(args, 0)));
        let delay = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let killed = Flag(u.truth(Value::arg(args, 2)));
        let debug = Flag(u.truth(Value::arg(args, 3)));

        let last_part: Value;
        let hit_tex: Value;
        let dir: Value;
        let shown = Flag(u.truth({
            let test = Flag(u.equals(
                u.get(this, "_hitMarkers")?,
                u.get(u.class("survarium.controls.Crosshair")?, "HIT_MARKERS_ALL")?,
            ));
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(
                        u.get(this, "_hitMarkers")?,
                        u.get(
                            u.class("survarium.controls.Crosshair")?,
                            "HIT_MARKERS_KILL_ONLY",
                        )?,
                    ));
                    if !u.truth(test) { test } else { killed }
                }
            }
        }));
        if (!(u.truth(shown)))
            && ((u.compare(value, Number(0.0), Comparison::Greater)) || (u.truth(killed)))
        {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_ignoreNewValues")?) {
            if u.truth(killed) {
                u.set(this, "_ignoreNewValues", Flag(false))?;
            } else {
                return Ok(Undefined);
            }
        }
        let container = u.path(this, &["bars", "barsContainer"])?;
        let frames = Number(f64::from(u.int(Number(
            (u.number(u.path(container, &["damage1", "totalFrames"])?)) - (1.0),
        ))));
        u.send(u.get(this, "bars")?, "gotoAndStop", &[Number(1.0)])?;
        let frame = Number(f64::from(u.int(u.plus(
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number((u.number(value)) * (u.number(frames)))],
            )?,
            Number(1.0),
        )) as u32));
        let update_parts = u.bind(scope, set_damage_callback);
        u.send(u.get(container, "damage1")?, "gotoAndStop", &[frame])?;
        u.send(u.get(container, "damage2")?, "gotoAndStop", &[frame])?;
        u.send(u.get(container, "damage3")?, "gotoAndStop", &[frame])?;
        u.send(u.get(container, "damage4")?, "gotoAndStop", &[frame])?;
        if u.compare(frame, Number(1.0), Comparison::Greater) {
            u.call(update_parts, &[u.get(container, "damage1")?])?;
            u.call(update_parts, &[u.get(container, "damage2")?])?;
            u.call(update_parts, &[u.get(container, "damage3")?])?;
            u.call(update_parts, &[u.get(container, "damage4")?])?;
        }
        if (u.truth(killed)) && (u.compare(frame, Number(2.0), Comparison::GreaterEqual)) {
            u.set(this, "_ignoreNewValues", Flag(true))?;
            last_part = u.coerce(
                u.plus(u.text("part_"), u.string(Number((u.number(frame)) - (1.0)))),
                Kind::String,
            );
            u.send(
                u.at(u.get(container, "damage1")?, last_part)?,
                "gotoAndStop",
                &[Number(2.0)],
            )?;
            u.send(
                u.at(u.get(container, "damage2")?, last_part)?,
                "gotoAndStop",
                &[Number(2.0)],
            )?;
            u.send(
                u.at(u.get(container, "damage3")?, last_part)?,
                "gotoAndStop",
                &[Number(2.0)],
            )?;
            u.send(
                u.at(u.get(container, "damage4")?, last_part)?,
                "gotoAndStop",
                &[Number(2.0)],
            )?;
        }
        if u.truth(debug) {
            hit_tex = u.construct(u.class("HitText")?, &[])?;
            u.send(this, "addChild", &[hit_tex])?;
            u.set(hit_tex, "x", Number(-106.0))?;
            u.set(hit_tex, "y", Number(-51.0))?;
            dir = Number(
                (90.0)
                    - ((u.number(u.plus(
                        Number(10.0),
                        Number((u.number(u.send(u.class("Math")?, "random", &[])?)) * (25.0)),
                    ))) * (u.number(
                        if u.compare(
                            u.send(u.class("Math")?, "random", &[])?,
                            Number(0.5),
                            Comparison::Greater,
                        ) {
                            Number(-1.0)
                        } else {
                            Number(1.0)
                        },
                    ))),
            );
            u.send(
                hit_tex,
                "startMove",
                &[dir, Number((u.number(value)) * (100.0)), killed],
            )?;
        }
        if !u.equals(u.get(this, "_timeOut")?, Number(-1.0)) {
            u.builtin(Builtin::CancelTimeout, &[u.get(this, "_timeOut")?])?;
            u.set(this, "_timeOut", Number(-1.0))?;
        }
        u.set(
            this,
            "_timeOut",
            u.builtin(Builtin::Timeout, &[u.get(this, "playBarsHide")?, delay])?,
        )?;
        Ok(Undefined)
    }

    fn play_bars_hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "bars")?, "gotoAndPlay", &[Number(1.0)])?;
        Ok(Undefined)
    }

    fn on_bars_animation_complete(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ignoreNewValues", Flag(false))?;
        Ok(Undefined)
    }

    fn hit_enemy(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["_hit", "parent"])?)) {
            u.send(u.get(this, "_hit")?, "gotoAndPlay", &[Number(2.0)])?;
            u.send(this, "addChild", &[u.get(this, "_hit")?])?;
        } else if u.compare(
            u.path(this, &["_hit", "currentFrame"])?,
            Number(5.0),
            Comparison::Less,
        ) {
            u.send(u.get(this, "_hit")?, "gotoAndPlay", &[Number(1.0)])?;
        } else {
            u.send(u.get(this, "_hit")?, "gotoAndPlay", &[Number(2.0)])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HIT_MARKERS_KILL_ONLY", Number(1.0))?;
        u.set(this, "HIT_MARKERS_HIDDEN", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_hit", u.construct(u.class("hitMark")?, &[])?)?;
        u.set(this, "_fov", Number(65.0))?;
        u.set(this, "_hrez", Number(1024.0))?;
        u.set(this, "_timeOut", Number(-1.0))?;
        u.set(this, "_maxDisp", Number(50.0))?;
        u.set(
            this,
            "_hitMarkers",
            u.get(u.class("survarium.controls.Crosshair")?, "HIT_MARKERS_ALL")?,
        )?;
        u.set(this, "_crosshairRequested", Flag(true))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(u.get(this, "_hit")?, "gotoAndStop", &[Number(0.0)])?;
        u.set(
            this,
            "_framesCount",
            u.path(this, &["crosshair_mc", "totalFrames"])?,
        )?;
        u.send(
            u.get(this, "bars")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "COMPLETE")?,
                u.get(this, "onBarsAnimationComplete")?,
            ],
        )?;
        u.send(this, "calculateMaxDisp", &[])?;
        Ok(Undefined)
    }
}

pub mod damage_indicator {
    use super::*;
    pub const DAMAGE_INDICATOR: Panel = Panel {
        name: "survarium.controls.DamageIndicator",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_framesCount", Kind::Uint),
            Field("damageInd", Kind::Reference),
            Field("_hitmarks_dir", Kind::Reference),
            Field("_hitmarks_orig", Kind::Reference),
            Field("_hitmark_radius", Kind::Number),
            Field("_direction", Kind::Number),
            Field("_hitmarkContainer", Kind::Reference),
            Field("_criticalInd", Kind::Reference),
            Method("setCriticalIndicator", set_critical_indicator),
            Method("setHitmarkContainer", set_hitmark_container),
            Method("setHP", set_hp),
            Method("reset", reset),
            Method("hit", hit),
            Method("updateHitmarks", update_hitmarks),
            Method("screenCentre", screen_centre),
            Method("crit", crit),
            Method("partHP", part_hp),
            Method("heal", heal),
            Method("setRadiation", set_radiation),
            Method("setToxic", set_toxic),
            Method("setBleeding", set_bleeding),
            Method("point_direction", point_direction),
        ],
        start: None,
        create: Some(build),
    };

    fn set_critical_indicator(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_criticalInd", value)?;
        Ok(Undefined)
    }

    fn set_hitmark_container(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_hitmarkContainer", value)?;
        Ok(Undefined)
    }

    fn set_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));

        let frame = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "_framesCount")?)) * ((u.number(vv)) / (100.0)),
            )],
        )?));
        u.send(u.get(this, "damageInd")?, "gotoAndStop", &[frame])?;
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut st: Value;
        u.set(this, "_hitmarkContainer", Null)?;
        {
            let iteration_values = u.get(this, "_hitmarks_dir")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                st = key_of;
                u.send(st, "stop", &[])?;
                if u.truth(u.get(st, "parent")?) {
                    u.send(u.get(st, "parent")?, "removeChild", &[st])?;
                }
                u.remove(u.get(this, "_hitmarks_dir")?, st)?;
                u.remove(u.get(this, "_hitmarks_orig")?, st)?;
                continue;
            }
        }
        Ok(Undefined)
    }

    fn hit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dir = Value::arg(args, 0);
        let direct = Number(u.number(args.get(2).copied().unwrap_or(Number(0.0))));

        let bm2 = u.construct(u.class("DirectionHitMark")?, &[])?;
        let centre = u.send(this, "screenCentre", &[])?;
        let px = Number(u.number(u.get(centre, "x")?));
        let py = Number(u.number(u.get(centre, "y")?));
        let x = Number(u.number(u.plus(
            px,
            Number((u.number(u.get(dir, "x")?)) * (u.number(u.get(this, "_hitmark_radius")?))),
        )));
        let y = Number(u.number(u.plus(
            py,
            Number((-(u.number(u.get(dir, "y")?))) * (u.number(u.get(this, "_hitmark_radius")?))),
        )));
        u.set(bm2, "x", x)?;
        u.set(bm2, "y", y)?;
        u.put(
            u.get(this, "_hitmarks_dir")?,
            bm2,
            u.get(this, "_direction")?,
        )?;
        u.put(u.get(this, "_hitmarks_orig")?, bm2, direct)?;
        let dir3 = Number(u.number(u.plus(
            u.send(
                this,
                "point_direction",
                &[px, Number(-(u.number(py))), x, Number(-(u.number(y)))],
            )?,
            Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
        )));
        u.set(
            bm2,
            "rotation",
            Number((u.number(dir3)) * ((180.0) / (u.number(u.get(u.class("Math")?, "PI")?)))),
        )?;
        u.send(u.get(this, "_hitmarkContainer")?, "addChild", &[bm2])?;
        Ok(Undefined)
    }

    fn update_hitmarks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let mut st: Value;
        let mut dir: Value;
        let mut dir_orig: Value;
        let mut new_direct: Value;
        let mut point: Value;
        let mut px: Value;
        let mut py: Value;
        let mut nx: Value;
        let mut ny: Value;
        let mut dir3: Value;

        u.set(this, "_direction", value)?;
        let mut centre = Null;
        {
            let iteration_values = u.get(this, "_hitmarks_dir")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                st = key_of;
                if (!(u.truth(st))) || (!(u.truth(u.get(st, "parent")?))) {
                    u.remove(u.get(this, "_hitmarks_dir")?, st)?;
                    u.remove(u.get(this, "_hitmarks_orig")?, st)?;
                } else {
                    dir = Number(u.number(u.at(u.get(this, "_hitmarks_dir")?, st)?));
                    dir_orig = Number(u.number(u.at(u.get(this, "_hitmarks_orig")?, st)?));
                    new_direct = Number(u.number(u.plus(
                        Number((u.number(dir)) - (u.number(u.get(this, "_direction")?))),
                        dir_orig,
                    )));
                    point = u.construct(
                        u.class("Point")?,
                        &[
                            u.send(u.class("Math")?, "cos", &[new_direct])?,
                            u.send(u.class("Math")?, "sin", &[new_direct])?,
                        ],
                    )?;
                    if centre.missing() {
                        centre = u.send(this, "screenCentre", &[])?;
                    }
                    px = Number(u.number(u.get(centre, "x")?));
                    py = Number(u.number(u.get(centre, "y")?));
                    nx = Number(u.number(u.plus(
                        px,
                        Number(
                            (u.number(u.get(point, "x")?))
                                * (u.number(u.get(this, "_hitmark_radius")?)),
                        ),
                    )));
                    ny = Number(u.number(u.plus(
                        py,
                        Number(
                            (-(u.number(u.get(point, "y")?)))
                                * (u.number(u.get(this, "_hitmark_radius")?)),
                        ),
                    )));
                    u.set(st, "x", nx)?;
                    u.set(st, "y", ny)?;
                    dir3 = Number(u.number(u.plus(
                        u.send(
                            this,
                            "point_direction",
                            &[px, Number(-(u.number(py))), nx, Number(-(u.number(ny)))],
                        )?,
                        Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
                    )));
                    u.set(
                        st,
                        "rotation",
                        Number(
                            (u.number(dir3))
                                * ((180.0) / (u.number(u.get(u.class("Math")?, "PI")?))),
                        ),
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn screen_centre(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_hitmarkContainer")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    Number((u.number(u.path(this, &["stage", "stageWidth"])?)) / (2.0)),
                    Number((u.number(u.path(this, &["stage", "stageHeight"])?)) / (2.0)),
                ],
            )?],
        )
    }

    fn crit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(u.get(this, "_criticalInd")?, "crit", &[part_id, value])?;
        Ok(Undefined)
    }

    fn part_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));
        let break_point = Number(u.number(Value::arg(args, 2)));
        u.send(
            u.get(this, "_criticalInd")?,
            "partHP",
            &[part_id, value, break_point],
        )?;
        Ok(Undefined)
    }

    fn heal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "_criticalInd")?, "heal", &[part_id])?;
        Ok(Undefined)
    }

    fn set_radiation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "_criticalInd")?, "setRadiation", &[vv])?;
        Ok(Undefined)
    }

    fn set_toxic(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "_criticalInd")?, "setToxic", &[vv])?;
        Ok(Undefined)
    }

    fn set_bleeding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "_criticalInd")?, "setBleeding", &[vv])?;
        Ok(Undefined)
    }

    fn point_direction(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let x1 = Number(u.number(Value::arg(args, 0)));
        let y1 = Number(u.number(Value::arg(args, 1)));
        let x2 = Number(u.number(Value::arg(args, 2)));
        let y2 = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "atan2",
            &[
                Number((u.number(y1)) - (u.number(y2))),
                Number((u.number(x2)) - (u.number(x1))),
            ],
        )?)))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_hitmarks_dir",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_hitmarks_orig",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(this, "_hitmark_radius", Number(230.0))?;
        u.set(this, "_direction", Number(0.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "_framesCount", u.get(this, "totalFrames")?)?;
        u.set(u.get(this, "damageInd")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod death_eyes {
    use super::*;
    pub const DEATH_EYES: Panel = Panel {
        name: "survarium.controls.DeathEyes",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("DIMS", Kind::Reference),
            Field("TICK_WAIT", Kind::Int),
            Field("WASH", Kind::Number),
            Field("WASH_COLOUR", Kind::Uint),
            Method("dimAt", dim_at),
            Method("washAt", wash_at),
            Method("opennessAt", openness_at),
            Method("secondsOf", seconds_of),
            Method("isDigit", is_digit),
        ],
        instance: &[
            Field("_shade", Kind::Reference),
            Field("_black", Kind::Reference),
            Field("_width", Kind::Number),
            Field("_height", Kind::Number),
            Field("_seconds", Kind::Int),
            Field("_start", Kind::Number),
            Field("_end", Kind::Number),
            Field("_changed", Kind::Number),
            Field("_progress", Kind::Number),
            Field("_openness", Kind::Number),
            Read("openness", get_openness),
            Read("progress", get_progress),
            Read("black", get_black),
            Write("black", set_black),
            Method("place", place),
            Method("countdown", countdown),
            Method("onFrame", on_frame),
            Method("update", update),
            Method("drawBlack", draw_black),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn dim_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Number(u.number(Value::arg(args, 0)));
        let mut dim: Value;
        let mut d: Value;

        let mut sum = Number(0.0);
        {
            let iteration_values = u.get(this, "DIMS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dim = u.at(iteration_values, key_of)?;
                d = Number(
                    ((u.number(p)) - (u.number(u.at(dim, Number(0.0))?)))
                        / (u.number(u.at(dim, Number(1.0))?)),
                );
                if (u.compare(d, Number(-1.0), Comparison::Greater))
                    && (u.compare(d, Number(1.0), Comparison::Less))
                {
                    sum = Number(u.number(u.plus(
                        sum,
                        Number(
                            ((u.number(u.at(dim, Number(2.0))?)) * (0.5))
                                * (u.number(u.plus(
                                    Number(1.0),
                                    u.send(
                                        u.class("Math")?,
                                        "cos",
                                        &[Number(
                                            (u.number(u.get(u.class("Math")?, "PI")?))
                                                * (u.number(d)),
                                        )],
                                    )?,
                                ))),
                        ),
                    )));
                }
            }
        }
        Ok(Number(u.number(sum)))
    }

    fn wash_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            (u.number(u.get(this, "WASH")?))
                * (u.number(u.send(
                    u.class("Math")?,
                    "pow",
                    &[
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[
                                Number(0.0),
                                u.send(u.class("Math")?, "min", &[Number(1.0), p])?,
                            ],
                        )?,
                        Number(1.2),
                    ],
                )?)),
        ))
    }

    fn openness_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut p = Number(u.number(Value::arg(args, 0)));
        p = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(u.class("Math")?, "min", &[Number(1.0), p])?,
            ],
        )?));
        Ok(Number(
            ((1.0) - (u.number(u.send(this, "washAt", &[p])?)))
                * ((1.0) - (u.number(u.send(this, "dimAt", &[p])?))),
        ))
    }

    fn seconds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);

        let colon = Number(f64::from(u.int(if text.missing() {
            Number(-1.0)
        } else {
            u.send(text, "lastIndexOf", &[u.text(":")])?
        })));
        let mut from = Number(f64::from(u.int(colon)));
        let mut to = Number(f64::from(u.int(u.plus(colon, Number(1.0)))));
        if u.compare(colon, Number(0.0), Comparison::Less) {
            return Ok(Number(0.0));
        }

        while (u.compare(from, Number(0.0), Comparison::Greater))
            && (u.truth(u.send(
                this,
                "isDigit",
                &[u.send(text, "charAt", &[Number((u.number(from)) - (1.0))])?],
            )?))
        {
            u.iteration()?;
            from = Number(f64::from(u.int(Number((u.number(from)) - 1.0))));
        }

        while (u.compare(to, u.get(text, "length")?, Comparison::Less))
            && (u.truth(u.send(this, "isDigit", &[u.send(text, "charAt", &[to])?])?))
        {
            u.iteration()?;
            to = Number(f64::from(u.int(Number((u.number(to)) + 1.0))));
        }
        if ((u.equals(from, colon)) || (u.equals(to, u.plus(colon, Number(1.0)))))
            || (!u.equals(to, u.get(text, "length")?))
        {
            return Ok(Number(0.0));
        }
        Ok(Number(f64::from(u.int(u.plus(
            Number((f64::from(u.int(u.send(text, "substring", &[from, colon])?))) * (60.0)),
            Number(f64::from(u.int(u.send(
                text,
                "substring",
                &[u.plus(colon, Number(1.0)), to],
            )?))),
        )))))
    }

    fn is_digit(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let c = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth({
            let test = Flag(u.compare(c, u.text("0"), Comparison::GreaterEqual));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(c, u.text("9"), Comparison::LessEqual))
            }
        })))
    }

    fn get_openness(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_openness")?)))
    }

    fn get_progress(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_progress")?)))
    }

    fn get_black(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["_black", "visible"])?)))
    }

    fn set_black(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let on = Flag(u.truth(Value::arg(args, 0)));
        if !u.equals(on, u.path(this, &["_black", "visible"])?) {
            u.set(u.get(this, "_black")?, "visible", on)?;
            u.send(this, "drawBlack", &[])?;
            u.send(this, "update", &[])?;
        }
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));
        let height = Number(u.number(Value::arg(args, 1)));
        if ((u.compare(width, Number(0.0), Comparison::Greater))
            && (u.compare(height, Number(0.0), Comparison::Greater)))
            && ((!u.equals(width, u.get(this, "_width")?))
                || (!u.equals(height, u.get(this, "_height")?)))
        {
            u.set(this, "_width", width)?;
            u.set(this, "_height", height)?;
            u.send(this, "drawBlack", &[])?;
            u.send(this, "update", &[])?;
        }
        Ok(Undefined)
    }

    fn countdown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let mut now = Number(u.number(args.get(1).copied().unwrap_or(Number(f64::NAN))));

        let seconds = Number(f64::from(u.int(u.send(
            u.class("survarium.controls.DeathEyes")?,
            "secondsOf",
            &[text],
        )?)));
        if u.truth(u.builtin(Builtin::IsNan, &[now])?) {
            now = Number(u.number(u.builtin(Builtin::Time, &[])?));
        }
        if u.equals(seconds, Number(0.0)) {
            u.set(this, "_seconds", Number(0.0))?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onFrame")?,
                ],
            )?;
            u.send(this, "update", &[])?;
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_seconds")?, Number(0.0)) {
            u.set(this, "_start", now)?;
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onFrame")?,
            ],
        )?;
        if !u.equals(seconds, u.get(this, "_seconds")?) {
            u.set(
                this,
                "_end",
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        u.plus(now, Number((u.number(seconds)) * (1000.0))),
                        u.plus(u.get(this, "_start")?, Number(1.0)),
                    ],
                )?,
            )?;
            u.set(this, "_changed", now)?;
            u.set(this, "_seconds", seconds)?;
        }
        u.send(this, "update", &[now])?;
        Ok(Undefined)
    }

    fn on_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "update", &[])?;
        Ok(Undefined)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut now = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        if u.truth(u.builtin(Builtin::IsNan, &[now])?) {
            now = Number(u.number(u.builtin(Builtin::Time, &[])?));
        }
        if u.equals(u.get(this, "_seconds")?, Number(0.0)) {
            u.set(this, "_progress", Number(0.0))?;
            u.set(this, "_openness", Number(1.0))?;
            u.set(this, "visible", u.path(this, &["_black", "visible"])?)?;
            return Ok(Undefined);
        }
        if u.compare(
            now,
            u.plus(
                u.get(this, "_changed")?,
                u.get(u.class("survarium.controls.DeathEyes")?, "TICK_WAIT")?,
            ),
            Comparison::GreaterEqual,
        ) {
            now = Number(u.number(u.plus(
                u.get(this, "_changed")?,
                u.get(u.class("survarium.controls.DeathEyes")?, "TICK_WAIT")?,
            )));
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onFrame")?,
                ],
            )?;
        }
        u.set(
            this,
            "_progress",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number(1.0),
                            Number(
                                ((u.number(now)) - (u.number(u.get(this, "_start")?)))
                                    / ((u.number(u.get(this, "_end")?))
                                        - (u.number(u.get(this, "_start")?))),
                            ),
                        ],
                    )?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_openness",
            u.send(
                u.class("survarium.controls.DeathEyes")?,
                "opennessAt",
                &[u.get(this, "_progress")?],
            )?,
        )?;
        u.send(this, "draw", &[])?;
        u.set(this, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn draw_black(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let g = u.path(this, &["_black", "graphics"])?;
        u.send(g, "clear", &[])?;
        if !(u.truth(u.path(this, &["_black", "visible"])?)) {
            return Ok(Undefined);
        }
        u.send(g, "beginFill", &[Number(0.0), Number(1.0)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_width")?,
                u.get(this, "_height")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let p = Number(u.number(u.get(this, "_progress")?));
        let dim = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                u.send(u.class("survarium.controls.DeathEyes")?, "dimAt", &[p])?,
            ],
        )?));
        let core = Number((255.0) * ((0.58) - ((0.33) * (u.number(p)))));
        let rim = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                dim,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(1.0),
                        Number((0.85) * (u.number(u.send(u.class("Math")?, "sqrt", &[p])?))),
                    ],
                )?,
            ],
        )?));
        let box_ = u.construct(u.class("Matrix")?, &[])?;
        let g = u.path(this, &["_shade", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(u.class("survarium.controls.DeathEyes")?, "WASH_COLOUR")?,
                u.send(u.class("survarium.controls.DeathEyes")?, "washAt", &[p])?,
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_width")?,
                u.get(this, "_height")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            box_,
            "createGradientBox",
            &[
                Number((u.number(u.get(this, "_width")?)) * (1.3)),
                Number((u.number(u.get(this, "_height")?)) * (1.6)),
                Number(0.0),
                Number((-(u.number(u.get(this, "_width")?))) * (0.15)),
                Number((-(u.number(u.get(this, "_height")?))) * (0.3)),
            ],
        )?;
        u.send(
            g,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "RADIAL")?,
                u.list(&[Number(0.0), Number(0.0), Number(0.0)]),
                u.list(&[dim, dim, rim]),
                u.list(&[
                    Number(0.0),
                    core,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[Number(255.0), u.plus(core, Number(107.0))],
                    )?,
                ]),
                box_,
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_width")?,
                u.get(this, "_height")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            box_,
            "createGradientBox",
            &[
                u.get(this, "_width")?,
                Number((u.number(u.get(this, "_height")?)) * (0.6)),
                Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
                Number(0.0),
                Number(0.0),
            ],
        )?;
        u.send(
            g,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "LINEAR")?,
                u.list(&[Number(0.0), Number(0.0)]),
                u.list(&[Number((0.2) * (u.number(p))), Number(0.0)]),
                u.list(&[Number(0.0), Number(255.0)]),
                box_,
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_width")?,
                Number((u.number(u.get(this, "_height")?)) * (0.6)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "DIMS",
            u.list(&[
                u.list(&[Number(0.22), Number(0.03), Number(0.1)]),
                u.list(&[Number(0.48), Number(0.035), Number(0.1)]),
                u.list(&[Number(0.74), Number(0.04), Number(0.12)]),
            ]),
        )?;
        u.set(this, "TICK_WAIT", Number(1100.0))?;
        u.set(this, "WASH", Number(0.6))?;
        u.set(this, "WASH_COLOUR", Number(1447446.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_shade", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "_black", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "_width", Number(1280.0))?;
        u.set(this, "_height", Number(720.0))?;
        u.set(this, "_start", Number(0.0))?;
        u.set(this, "_end", Number(0.0))?;
        u.set(this, "_changed", Number(0.0))?;
        u.set(this, "_progress", Number(0.0))?;
        u.set(this, "_openness", Number(1.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_shade")?])?;
        u.set(u.get(this, "_black")?, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_black")?])?;
        Ok(Undefined)
    }
}

pub mod forced_view {
    use super::*;
    pub const FORCED_VIEW: Panel = Panel {
        name: "survarium.controls.ForcedView",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_layer", Kind::Reference),
            Field("_whenForced", Kind::Reference),
            Field("_onTab", Kind::Reference),
            Field("_whileTyping", Kind::Reference),
            Field("_history", Kind::Reference),
            Field("_forced", Kind::Boolean),
            Field("_tab", Kind::Boolean),
            Field("_typing", Kind::Boolean),
            Field("_historyShown", Kind::Boolean),
            Field("_notice", Kind::Boolean),
            Write("notice", set_notice),
            Field("_kept", Kind::Reference),
            Read("forced", get_forced),
            Write("forced", set_forced),
            Write("tab", set_tab),
            Write("typing", set_typing),
            Method("parts", parts),
            Method("refresh", refresh),
        ],
        start: None,
        create: Some(build),
    };

    fn set_notice(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_notice", value)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn get_forced(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_forced")?)))
    }

    fn set_forced(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_forced", value)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn set_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_tab", value)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn set_typing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_typing", value)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn parts_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let part = Value::arg(args, 0);
        let i = Number(f64::from(u.int(Value::arg(args, 1))));
        let all = Value::arg(args, 2);
        Ok(Flag(u.truth({
            let test = Flag(!part.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.send(all, "indexOf", &[part])?, i))
            }
        })))
    }

    fn parts(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);

        if !(u.truth(u.get(this, "_forced")?)) {
            return Ok(u.list(&[]));
        }
        let mut parts = u.send(this, "_whenForced", &[])?;
        if u.truth(u.get(this, "_tab")?) {
            parts = u.send(parts, "concat", &[u.send(this, "_onTab", &[])?])?;
        }
        if (u.truth(u.get(this, "_typing")?)) || (u.truth(u.get(this, "_notice")?)) {
            parts = u.send(parts, "concat", &[u.send(this, "_whileTyping", &[])?])?;
        }
        u.send(parts, "filter", &[u.bind(scope, parts_callback)])
    }

    fn refresh_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let part = Value::arg(args, 0);
        Ok(Flag(u.equals(
            u.send(u.get(outer, "now")?, "indexOf", &[part])?,
            Number(-1.0),
        )))
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("now", Null)]);

        u.set(scope, "now", u.send(this, "parts", &[])?)?;
        u.send(
            u.get(this, "_layer")?,
            "keep",
            &[
                u.send(
                    u.get(this, "_kept")?,
                    "filter",
                    &[u.bind(scope, refresh_callback)],
                )?,
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "_layer")?,
            "keep",
            &[u.get(scope, "now")?, Flag(true)],
        )?;
        u.set(this, "_kept", u.get(scope, "now")?)?;
        let history = Flag(u.truth({
            let test = {
                let test = u.get(this, "_forced")?;
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = u.get(this, "_tab")?;
                        if u.truth(test) {
                            test
                        } else {
                            u.get(this, "_notice")?
                        }
                    }
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_typing")?)))
            }
        }));
        if !u.equals(history, u.get(this, "_historyShown")?) {
            u.set(this, "_historyShown", history)?;
            u.send(this, "_history", &[history])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let layer = Value::arg(args, 0);
        let when_forced = Value::arg(args, 1);
        let on_tab = Value::arg(args, 2);
        let while_typing = Value::arg(args, 3);
        let history = Value::arg(args, 4);
        u.set(this, "_kept", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_layer", layer)?;
        u.set(this, "_whenForced", when_forced)?;
        u.set(this, "_onTab", on_tab)?;
        u.set(this, "_whileTyping", while_typing)?;
        u.set(this, "_history", history)?;
        Ok(Undefined)
    }
}

pub mod hold_charge {
    use super::*;
    pub const HOLD_CHARGE: Panel = Panel {
        name: "survarium.controls.HoldCharge",
        base: "Shape",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("CROSSHAIR", Kind::Uint),
            Field("FIRED", Kind::Uint),
            Field("FLASH_FRAMES", Kind::Int),
            Field("RADIUS", Kind::Number),
            Field("DIM", Kind::Number),
        ],
        instance: &[
            Field("_cell", Kind::Reference),
            Field("permille", Kind::Uint),
            Field("flash", Kind::Int),
            Method("show", show),
            Method("onFlash", on_flash),
            Method("endFlash", end_flash),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cell = Value::arg(args, 0);
        let permille = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.compare(
            permille,
            u.get(u.class("survarium.controls.HoldCharge")?, "FIRED")?,
            Comparison::GreaterEqual,
        ) {
            u.set(this, "_cell", cell)?;
            u.set(this, "permille", Number(0.0))?;
            if u.equals(u.get(this, "flash")?, Number(0.0)) {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "ENTER_FRAME")?,
                        u.get(this, "onFlash")?,
                    ],
                )?;
            }
            u.set(
                this,
                "flash",
                u.get(u.class("survarium.controls.HoldCharge")?, "FLASH_FRAMES")?,
            )?;
            u.send(this, "draw", &[])?;
            return Ok(Undefined);
        }
        if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::Greater) {
            if u.equals(permille, Number(0.0)) {
                return Ok(Undefined);
            }
            u.send(this, "endFlash", &[])?;
        }
        u.set(this, "_cell", cell)?;
        u.set(this, "permille", permille)?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn on_flash(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "flash",
            Number((u.number(u.get(this, "flash")?)) - 1.0),
        )?;
        if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::LessEqual) {
            u.send(this, "endFlash", &[])?;
        }
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn end_flash(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "flash", Number(0.0))?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onFlash")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut angle: Value;
        let g = u.get(this, "graphics")?;
        u.send(g, "clear", &[])?;
        if (u.equals(u.get(this, "flash")?, Number(0.0)))
            && (u.equals(u.get(this, "permille")?, Number(0.0)))
        {
            return Ok(Undefined);
        }
        let part = Number(u.number(
            if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::Greater) {
                Number(1.0)
            } else {
                Number(
                    (u.number(u.get(this, "permille")?))
                        / (u.number(u.get(u.class("survarium.controls.HoldCharge")?, "FIRED")?)),
                )
            },
        ));
        let strength = Number(u.number(
            if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::Greater) {
                Number(
                    (u.number(u.get(this, "flash")?))
                        / (u.number(
                            u.get(u.class("survarium.controls.HoldCharge")?, "FLASH_FRAMES")?,
                        )),
                )
            } else {
                u.plus(
                    u.get(u.class("survarium.controls.HoldCharge")?, "DIM")?,
                    Number(
                        ((1.0)
                            - (u.number(u.get(u.class("survarium.controls.HoldCharge")?, "DIM")?)))
                            * (u.number(part)),
                    ),
                )
            },
        ));
        let colour = Number(f64::from(u.int(
            if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::Greater) {
                Number(10279150.0)
            } else {
                Number(499157.0)
            },
        ) as u32));
        if !u.get(this, "_cell")?.missing() {
            u.send(g, "lineStyle", &[Number(2.0), colour, strength, Flag(true)])?;
            u.send(
                g,
                "drawRect",
                &[
                    u.plus(u.path(this, &["_cell", "x"])?, Number(1.0)),
                    u.plus(u.path(this, &["_cell", "y"])?, Number(1.0)),
                    Number((u.number(u.path(this, &["_cell", "width"])?)) - (2.0)),
                    Number((u.number(u.path(this, &["_cell", "height"])?)) - (2.0)),
                ],
            )?;
            u.send(g, "lineStyle", &[])?;
            u.send(g, "beginFill", &[colour, strength])?;
            u.send(
                g,
                "drawRect",
                &[
                    u.plus(u.path(this, &["_cell", "x"])?, Number(2.0)),
                    u.plus(u.path(this, &["_cell", "y"])?, Number(2.0)),
                    Number(
                        ((u.number(u.path(this, &["_cell", "width"])?)) - (4.0)) * (u.number(part)),
                    ),
                    Number(3.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            return Ok(Undefined);
        }
        u.send(
            g,
            "lineStyle",
            &[
                Number(2.0),
                colour,
                if u.compare(u.get(this, "flash")?, Number(0.0), Comparison::Greater) {
                    Number(
                        (u.number(strength))
                            * (u.number(u.get(u.class("survarium.controls.HoldCharge")?, "DIM")?)),
                    )
                } else {
                    u.get(u.class("survarium.controls.HoldCharge")?, "DIM")?
                },
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.controls.HoldCharge")?, "RADIUS")?,
            ],
        )?;
        u.send(g, "lineStyle", &[Number(2.0), colour, strength])?;
        let steps = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(part)) * (48.0))],
                )?,
            ],
        )?)));
        u.send(
            g,
            "moveTo",
            &[
                Number(0.0),
                Number(-(u.number(u.get(u.class("survarium.controls.HoldCharge")?, "RADIUS")?))),
            ],
        )?;
        let mut i = Number(f64::from(u.int(Number(1.0))));
        while u.compare(i, steps, Comparison::LessEqual) {
            u.iteration()?;
            angle = Number(u.number(u.plus(
                Number((-(u.number(u.get(u.class("Math")?, "PI")?))) / (2.0)),
                Number(
                    ((((2.0) * (u.number(u.get(u.class("Math")?, "PI")?))) * (u.number(part)))
                        * (u.number(i)))
                        / (u.number(steps)),
                ),
            )));
            u.send(
                g,
                "lineTo",
                &[
                    Number(
                        (u.number(u.get(u.class("survarium.controls.HoldCharge")?, "RADIUS")?))
                            * (u.number(u.send(u.class("Math")?, "cos", &[angle])?)),
                    ),
                    Number(
                        (u.number(u.get(u.class("survarium.controls.HoldCharge")?, "RADIUS")?))
                            * (u.number(u.send(u.class("Math")?, "sin", &[angle])?)),
                    ),
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(g, "lineStyle", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srpHoldCharge"))?;
        u.set(this, "CROSSHAIR", Number(6.0))?;
        u.set(this, "FIRED", Number(1000.0))?;
        u.set(this, "FLASH_FRAMES", Number(12.0))?;
        u.set(this, "RADIUS", Number(15.0))?;
        u.set(this, "DIM", Number(0.3))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Shape", &[])?;
        u.set(
            this,
            "name",
            u.get(u.class("survarium.controls.HoldCharge")?, "NAME")?,
        )?;
        Ok(Undefined)
    }
}

pub mod hud_overlay {
    use super::*;
    pub const HUD_OVERLAY: Panel = Panel {
        name: "survarium.controls.HUD_overlay",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("top_c", Kind::Reference),
            Field("top_cr", Kind::Reference),
            Field("bottom_cr", Kind::Reference),
            Method("update", update),
        ],
        start: None,
        create: None,
    };

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scale = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "top_c")?,
            "x",
            Number(
                ((u.number(u.path(this, &["stage", "stageWidth"])?)) / (u.number(scale))) / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "top_cr")?,
            "x",
            Number(
                ((u.number(u.path(this, &["stage", "stageWidth"])?)) / (u.number(scale)))
                    - (u.number(u.path(this, &["top_cr", "width"])?)),
            ),
        )?;
        u.set(
            u.get(this, "bottom_cr")?,
            "y",
            Number(
                ((u.number(u.path(this, &["stage", "stageHeight"])?)) / (u.number(scale)))
                    - (u.number(u.path(this, &["bottom_cr", "height"])?)),
            ),
        )?;
        Ok(Undefined)
    }
}

pub mod item_renderer_text {
    use super::*;
    pub const ITEM_RENDERER_TEXT: Panel = Panel {
        name: "survarium.controls.ItemRendererText",
        base: "survarium.controls.ItemRendererCore",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldLevel", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textFieldLevel")?) {
            u.set(
                u.get(this, "textFieldLevel")?,
                "text",
                u.send(
                    u.class("survarium.Util")?,
                    "getRomanNumeral",
                    &[u.path(this, &["_data", "equipmentLevel"])?],
                )?,
            )?;
        }
        u.set(
            u.get(this, "textFieldName")?,
            "text",
            u.path(this, &["_data", "name"])?,
        )?;
        Ok(Undefined)
    }
}

pub mod item_renderer_text_q_slot {
    use super::*;
    pub const ITEM_RENDERER_TEXT_Q_SLOT: Panel = Panel {
        name: "survarium.controls.ItemRendererTextQSlot",
        base: "survarium.controls.ItemRendererCore",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldCount", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textFieldCount")?) {
            u.set(
                u.get(this, "textFieldCount")?,
                "text",
                u.plus(u.text("x"), u.string(u.path(this, &["_data", "value"])?)),
            )?;
        }
        u.set(
            u.get(this, "textFieldName")?,
            "text",
            u.path(this, &["_data", "name"])?,
        )?;
        Ok(Undefined)
    }
}

pub mod kept_layer {
    use super::*;
    pub const KEPT_LAYER: Panel = Panel {
        name: "survarium.controls.KeptLayer",
        base: "Sprite",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_root", Kind::Reference),
            Field("_moved", Kind::Reference),
            Field("_keptAt", Kind::Reference),
            Method("place", place),
            Method("kept", kept),
            Method("keep", keep),
            Method("moved", moved),
        ],
        start: None,
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "transform")?,
            "matrix",
            u.path(this, &["_root", "transform", "matrix"])?,
        )?;
        Ok(Undefined)
    }

    fn kept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut part: Value;
        let parts = u.list(&[]);
        {
            let iteration_values = u.get(this, "_keptAt")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = key_of;
                u.send(parts, "push", &[part])?;
            }
        }
        Ok(parts)
    }

    fn keep(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let parts = Value::arg(args, 0);
        let kept = Flag(u.truth(Value::arg(args, 1)));
        let mut part: Value;
        let mut was: Value;
        let mut place: Value;
        let mut up: Value;
        let mut parent: Value;
        u.send(this, "place", &[])?;
        {
            let iteration_values = parts;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                if part.missing() {
                    continue;
                }
                was = u.at(u.get(this, "_keptAt")?, part)?;
                if ((u.truth(kept)) && (was.missing())) && (!u.get(part, "parent")?.missing()) {
                    place = u.send(u.path(part, &["transform", "matrix"])?, "clone", &[])?;
                    up = u.get(part, "parent")?;
                    while (!up.missing()) && (!u.equals(up, u.get(this, "_root")?)) {
                        u.iteration()?;
                        u.send(place, "concat", &[u.path(up, &["transform", "matrix"])?])?;
                        up = u.get(up, "parent")?;
                    }
                    u.put(
                        u.get(this, "_keptAt")?,
                        part,
                        u.record(&[
                            ("parent", u.get(part, "parent")?),
                            (
                                "index",
                                u.send(u.get(part, "parent")?, "getChildIndex", &[part])?,
                            ),
                            (
                                "matrix",
                                u.send(u.path(part, &["transform", "matrix"])?, "clone", &[])?,
                            ),
                        ]),
                    )?;
                    u.send(this, "addChild", &[part])?;
                    u.set(u.get(part, "transform")?, "matrix", place)?;
                    u.send(this, "moved", &[part])?;
                } else if (!(u.truth(kept))) && (!was.missing()) {
                    parent = u.cast(u.get(was, "parent")?, u.class("DisplayObjectContainer")?);
                    u.send(
                        parent,
                        "addChildAt",
                        &[
                            part,
                            u.send(
                                u.class("Math")?,
                                "min",
                                &[
                                    Number(f64::from(u.int(u.get(was, "index")?))),
                                    u.get(parent, "numChildren")?,
                                ],
                            )?,
                        ],
                    )?;
                    u.set(
                        u.get(part, "transform")?,
                        "matrix",
                        u.cast(u.get(was, "matrix")?, u.class("Matrix")?),
                    )?;
                    u.remove(u.get(this, "_keptAt")?, part)?;
                    u.send(this, "moved", &[part])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn moved(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Value::arg(args, 0);
        if !u.get(this, "_moved")?.missing() {
            u.send(this, "_moved", &[part])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let root = Value::arg(args, 0);
        let moved = args.get(1).copied().unwrap_or(Null);
        u.set(this, "_keptAt", u.construct(u.class("Dictionary")?, &[])?)?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_root", root)?;
        u.set(this, "_moved", moved)?;
        u.set(this, "mouseEnabled", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod mc_text_warning {
    use super::*;
    pub const MC_TEXT_WARNING: Panel = Panel {
        name: "survarium.controls.mc_text_warning",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("contextText", Kind::Reference),
            Field("icon", Kind::Reference),
            Method("configUI", config_ui),
            Method("setText", set_text),
            Method("draw", draw),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "constraints",
            u.construct(
                u.class("scaleform.clik.utils.Constraints")?,
                &[this, u.text("counterScale")],
            )?,
        )?;
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("contextText"),
                u.get(this, "contextText")?,
                Number(f64::from(1_i32 | 2_i32)),
            ],
        )?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[u.text("icon"), u.get(this, "icon")?, Number(16.0)],
        )?;
        Ok(Undefined)
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let border = Number(f64::from(u.int(Number(40.0))));
        u.set(u.get(this, "contextText")?, "text", value)?;
        let new_width = Number(f64::from(
            u.int(u.plus(u.path(this, &["contextText", "textWidth"])?, border)),
        ));
        u.set(this, "scaleX", Number((u.number(new_width)) / (265.0)))?;
        u.send(this, "setSize", &[new_width, u.get(this, "height")?])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod minimap {
    use super::*;
    pub const MINIMAP: Panel = Panel {
        name: "survarium.controls.Minimap",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("MAP_LOADED", Kind::String),
            Field("MAP_CLASSES", Kind::Reference),
            Field("currentMap", Kind::Reference),
            Field("RESEARCH_ID", Kind::Int),
            Field("HUNT_BASE_ID", Kind::Int),
            Field("HUNT_ARTEFACT_ID", Kind::Int),
            Field("CATCH_BATTERY_ID", Kind::Int),
        ],
        instance: &[
            Field("minimap", Kind::Reference),
            Field("compass", Kind::Reference),
            Field("sizeBitmap", Kind::Reference),
            Field("layoutData", Kind::Reference),
            Field("compass_border", Kind::Reference),
            Field("to_dir", Kind::Number),
            Field("_cx", Kind::Number),
            Field("_cy", Kind::Number),
            Field("_px", Kind::Number),
            Field("_py", Kind::Number),
            Field("_map_sx", Kind::Number),
            Field("_map_sy", Kind::Number),
            Field("_map_ox", Kind::Number),
            Field("_map_oy", Kind::Number),
            Field("_icons", Kind::Reference),
            Field("_objects", Kind::Reference),
            Field("_objects_static", Kind::Reference),
            Field("_rotable", Kind::Boolean),
            Field("_my_team", Kind::Int),
            Field("_teamKnown", Kind::Boolean),
            Field("_factionWars", Kind::Boolean),
            Read("factionWars", get_faction_wars),
            Write("factionWars", set_faction_wars),
            Field("_data", Kind::Reference),
            Field("_renderers", Kind::Reference),
            Field("_mapBitmap", Kind::Reference),
            Field("_minimapProps", Kind::Reference),
            Field("_centerPlayer", Kind::Boolean),
            Field("_mapVisibleRectangle", Kind::Reference),
            Field("_modeObjects", Kind::Reference),
            Field("_exeObjects", Kind::Reference),
            Field("_catchBattery", Kind::Boolean),
            Field("_catchCarriers", Kind::Reference),
            Field("_carrier", Kind::Int),
            Field("_localRing", Kind::Reference),
            Field("_frozen", Kind::Reference),
            Field("_revealed", Kind::Reference),
            Field("_names", Kind::Reference),
            Field("_namesShown", Kind::Boolean),
            Field("_held", Kind::Reference),
            Field("_groundX", Kind::Number),
            Field("_groundY", Kind::Number),
            Field("_turn", Kind::Number),
            Field("_arrowX", Kind::Number),
            Field("_arrowY", Kind::Number),
            Field("_arrowTurn", Kind::Number),
            Read("width", get_width),
            Read("height", get_height),
            Method("setPlayersData", set_players_data),
            Read("held", get_held),
            Write("held", set_held),
            Method("setPlayerNames", set_player_names),
            Read("namesShown", get_names_shown),
            Write("namesShown", set_names_shown),
            Method("shownName", shown_name),
            Method("showNames", show_names),
            Method("setResearchUnits", set_research_units),
            Method("setArtefactHunt", set_artefact_hunt),
            Read("catchBattery", get_catch_battery),
            Write("catchBattery", set_catch_battery),
            Method("setCatchBattery", set_catch_battery_2),
            Method("ringCatchCarrier", ring_catch_carrier),
            Method("catchCarrier", catch_carrier),
            Method("setObjectData", set_object_data),
            Write("frozen", set_frozen),
            Write("revealed", set_revealed),
            Method("clear_minimap", clear_minimap),
            Method("setData", set_data),
            Method("revealedEnemy", revealed_enemy),
            Method("frozenTeammate", frozen_teammate),
            Method("playerIcon", player_icon),
            Method("clear_objects", clear_objects),
            Method("angle_diff", angle_diff),
            Read("centerPlayer", get_center_player),
            Write("centerPlayer", set_center_player),
            Read("minimapRotation", get_minimap_rotation),
            Write("minimapRotation", set_minimap_rotation),
            Read("playerX", get_player_x),
            Write("playerX", set_player_x),
            Read("playerY", get_player_y),
            Write("playerY", set_player_y),
            Method("setRotable", set_rotable),
            Method("setProps", set_props),
            Read("hasMap", get_has_map),
            Method("getMapSize", get_map_size),
            Method("getVisibleRectangle", get_visible_rectangle),
            Method("updatePlayerPos", update_player_pos),
            Method("placeArrow", place_arrow),
            Method("turnArrow", turn_arrow),
            Method("placeGround", place_ground),
            Method("update_objectsRotation", update_objects_rotation),
            Method("updateObjectPos", update_object_pos),
            Method("point_direction", point_direction),
            Method("len_x", len_x),
            Method("len_y", len_y),
            Method("point_distance", point_distance),
            Method("update_objects", update_objects),
            Method("changeObject", change_object),
            Method("registerObject", register_object),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_faction_wars(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_factionWars")?)))
    }

    fn set_faction_wars(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_factionWars")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_factionWars", value)?;
        if (u.truth(u.get(this, "_data")?)) && (!(u.truth(u.get(this, "_held")?))) {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["compass", "width"])?)))
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["compass", "height"])?)))
    }

    fn set_players_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.truth(u.get(this, "_held")?) {
            u.set(u.get(this, "_held")?, "players", value)?;
            return Ok(Undefined);
        }
        u.send(this, "setData", &[value])?;
        Ok(Undefined)
    }

    fn get_held(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_held")?.missing()))
    }

    fn set_held(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        if u.equals(value, u.get(this, "held")?) {
            return Ok(Undefined);
        }
        if u.truth(value) {
            u.set(this, "_held", u.construct(u.class("HeldUpdates")?, &[])?)?;
            u.set(u.get(this, "_held")?, "players", u.get(this, "_data")?)?;
            return Ok(Undefined);
        }
        let updates = u.get(this, "_held")?;
        u.set(this, "_held", Null)?;
        if u.truth(u.get(updates, "local")?) {
            u.send(
                this,
                "updatePlayerPos",
                &[
                    u.at(u.get(updates, "local")?, Number(0.0))?,
                    u.at(u.get(updates, "local")?, Number(1.0))?,
                    u.at(u.get(updates, "local")?, Number(2.0))?,
                    u.at(u.get(updates, "local")?, Number(3.0))?,
                ],
            )?;
        }
        if u.truth(u.get(updates, "players")?) {
            u.send(this, "setData", &[u.get(updates, "players")?])?;
        }
        Ok(Undefined)
    }

    fn set_player_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        let mut row: Value;
        u.set(this, "_names", u.record(&[]))?;
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(this, "_names")?,
                    u.get(row, "id")?,
                    u.get(row, "name")?,
                )?;
            }
        }
        u.send(this, "showNames", &[])?;
        Ok(Undefined)
    }

    fn get_names_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_namesShown")?)))
    }

    fn set_names_shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_namesShown")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_namesShown", value)?;
        u.send(this, "showNames", &[])?;
        Ok(Undefined)
    }

    fn shown_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player = Value::arg(args, 0);

        if (!(u.truth(u.get(this, "_namesShown")?))) || (u.truth(u.get(player, "is_local_player")?))
        {
            return Ok(Null);
        }
        let name = u.at(u.get(this, "_names")?, u.get(player, "player_id")?)?;
        Ok(u.coerce(
            if (u.is(name, u.class("String")?)) && (!u.equals(name, u.text(""))) {
                name
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn show_names(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut icon: Value;
        let mut player: Value;
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(this, "_data")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                player = u.at(iteration_values, key_of)?;
                icon = u.cast(
                    u.at(u.get(this, "_objects")?, u.get(player, "player_id")?)?,
                    u.class("survarium.controls.MinimapObjectPlayer")?,
                );
                if u.truth(icon) {
                    u.send(icon, "showName", &[u.send(this, "shownName", &[player])?])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn set_research_units(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let units = Value::arg(args, 0);
        let own_team = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut point: Value;
        let mut i = Number(0.0);
        u.set(this, "_modeObjects", u.list(&[]))?;

        while u.compare(i, u.get(units, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "_modeObjects")?,
                "push",
                &[u.record(&[
                    (
                        "id",
                        u.plus(
                            u.get(u.class("survarium.controls.Minimap")?, "RESEARCH_ID")?,
                            u.get(u.at(units, i)?, "cp_id")?,
                        ),
                    ),
                    ("type", u.text("research_point")),
                    ("pos_x", u.get(u.at(units, i)?, "pos_x")?),
                    ("pos_y", u.get(u.at(units, i)?, "pos_y")?),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "setObjectData", &[u.get(this, "_exeObjects")?])?;
        i = Number(0.0);

        while u.compare(i, u.get(units, "length")?, Comparison::Less) {
            u.iteration()?;
            point = u.cast(
                u.at(
                    u.get(this, "_objects_static")?,
                    u.plus(
                        u.get(u.class("survarium.controls.Minimap")?, "RESEARCH_ID")?,
                        u.get(u.at(units, i)?, "cp_id")?,
                    ),
                )?,
                u.class("survarium.controls.ResearchMinimapPoint")?,
            );
            if u.truth(point) {
                u.send(
                    point,
                    "setState",
                    &[
                        u.get(u.at(units, i)?, "cp_id")?,
                        u.get(u.at(units, i)?, "owner")?,
                        u.get(u.at(units, i)?, "capturing")?,
                        u.get(u.at(units, i)?, "progress")?,
                        own_team,
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn set_artefact_hunt(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Value::arg(args, 0);

        let mut base: Value;
        let carrier = Number(f64::from(u.int(if state.missing() {
            Number(-1.0)
        } else {
            u.get(state, "carrier")?
        })));
        u.set(this, "_modeObjects", u.list(&[]))?;
        if !state.missing() {
            {
                let iteration_values = u.get(state, "bases")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    base = u.at(iteration_values, key_of)?;
                    u.send(
                        u.get(this, "_modeObjects")?,
                        "push",
                        &[u.record(&[
                            (
                                "id",
                                u.plus(
                                    u.get(u.class("survarium.controls.Minimap")?, "HUNT_BASE_ID")?,
                                    u.get(base, "team")?,
                                ),
                            ),
                            (
                                "type",
                                if !(u.truth(u.send(state, "isOwn", &[u.get(base, "team")?])?)) {
                                    u.text("base_enemy")
                                } else {
                                    if u.truth(u.get(state, "viewerCarries")?) {
                                        u.text("base_highlighted")
                                    } else {
                                        u.text("base")
                                    }
                                },
                            ),
                            ("pos_x", u.get(base, "x")?),
                            ("pos_y", u.get(base, "y")?),
                        ])],
                    )?;
                }
            }
            if u.equals(u.get(state, "artefact")?, Number(1.0)) {
                u.send(
                    u.get(this, "_modeObjects")?,
                    "push",
                    &[u.record(&[
                        (
                            "id",
                            u.get(u.class("survarium.controls.Minimap")?, "HUNT_ARTEFACT_ID")?,
                        ),
                        ("type", u.text("artefact_hunt_artefact")),
                        ("pos_x", u.get(state, "x")?),
                        ("pos_y", u.get(state, "y")?),
                    ])],
                )?;
            }
        }
        u.send(this, "setObjectData", &[u.get(this, "_exeObjects")?])?;
        u.set(
            this,
            "_localRing",
            u.send(
                u.class("survarium.controls.CarryRing")?,
                "update",
                &[
                    u.path(this, &["minimap", "player"])?,
                    u.get(this, "_localRing")?,
                    {
                        let test = Flag(!state.missing());
                        if !u.truth(test) {
                            test
                        } else {
                            u.get(state, "viewerCarries")?
                        }
                    },
                ],
            )?,
        )?;
        if !u.equals(carrier, u.get(this, "_carrier")?) {
            u.set(this, "_carrier", carrier)?;
            if (u.truth(u.get(this, "_data")?)) && (!(u.truth(u.get(this, "_held")?))) {
                u.send(this, "setData", &[u.get(this, "_data")?])?;
            }
        }
        Ok(Undefined)
    }

    fn get_catch_battery(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_catchBattery")?)))
    }

    fn set_catch_battery(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_catchBattery")?) {
            return Ok(Undefined);
        }
        u.set(this, "_catchBattery", value)?;
        if (u.truth(u.get(this, "_data")?)) && (!(u.truth(u.get(this, "_held")?))) {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        Ok(Undefined)
    }

    fn set_catch_battery_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let batteries = Value::arg(args, 0);
        let carriers = Value::arg(args, 1);

        u.set(this, "_modeObjects", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(batteries, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "_modeObjects")?,
                "push",
                &[u.record(&[
                    (
                        "id",
                        u.plus(
                            u.get(u.class("survarium.controls.Minimap")?, "CATCH_BATTERY_ID")?,
                            i,
                        ),
                    ),
                    ("type", u.text("artefact_hunt_artefact")),
                    ("pos_x", u.get(u.at(batteries, i)?, "x")?),
                    ("pos_y", u.get(u.at(batteries, i)?, "y")?),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "setObjectData", &[u.get(this, "_exeObjects")?])?;
        let changed = Flag(!u.equals(
            u.send(carriers, "join", &[u.text(",")])?,
            u.send(u.get(this, "_catchCarriers")?, "join", &[u.text(",")])?,
        ));
        u.set(this, "_catchCarriers", carriers)?;
        if ((u.truth(changed)) && (u.truth(u.get(this, "_data")?)))
            && (!(u.truth(u.get(this, "_held")?)))
        {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        u.send(this, "ringCatchCarrier", &[])?;
        Ok(Undefined)
    }

    fn ring_catch_carrier(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut player: Value;
        let mut carries = Flag(false);
        if (u.truth(u.get(this, "_catchBattery")?)) && (u.truth(u.get(this, "_data")?)) {
            i = Number(0.0);
            while u.compare(i, u.path(this, &["_data", "length"])?, Comparison::Less) {
                u.iteration()?;
                player = u.at(u.get(this, "_data")?, i)?;
                if (u.truth(u.get(player, "is_local_player")?))
                    && (u.truth(u.send(this, "catchCarrier", &[u.get(player, "player_id")?])?))
                {
                    carries = Flag(true);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        u.set(
            this,
            "_localRing",
            u.send(
                u.class("survarium.controls.CarryRing")?,
                "update",
                &[
                    u.path(this, &["minimap", "player"])?,
                    u.get(this, "_localRing")?,
                    carries,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn catch_carrier(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = u.get(this, "_catchBattery")?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.send(
                        u.get(this, "_catchCarriers")?,
                        "indexOf",
                        &[Number(f64::from(u.int(place)))],
                    )?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ))
            }
        })))
    }

    fn set_object_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let exe_objects = Value::arg(args, 0);
        let mut v_obj: Value;

        let mut i = Number(0.0);
        let mut value = u.list(&[]);
        u.set(this, "_exeObjects", exe_objects)?;

        while u.compare(i, u.get(exe_objects, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(value, "push", &[u.at(exe_objects, i)?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        value = u.send(value, "concat", &[u.get(this, "_modeObjects")?])?;
        i = Number(0.0);

        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            v_obj = u.at(value, i)?;
            if (!(u.truth(u.at(u.get(this, "_objects_static")?, u.get(v_obj, "id")?)?)))
                || (!(u.is(
                    u.at(u.get(this, "_objects_static")?, u.get(v_obj, "id")?)?,
                    u.cast(
                        u.at(u.get(this, "_icons")?, u.get(v_obj, "type")?)?,
                        u.class("Class")?,
                    ),
                )))
            {
                u.send(
                    this,
                    "registerObject",
                    &[
                        u.get(v_obj, "id")?,
                        u.get(v_obj, "type")?,
                        u.get(v_obj, "pos_x")?,
                        u.get(v_obj, "pos_y")?,
                        u.get(this, "_objects_static")?,
                    ],
                )?;
            } else {
                u.send(
                    this,
                    "updateObjectPos",
                    &[
                        u.get(v_obj, "id")?,
                        u.get(v_obj, "pos_x")?,
                        u.get(v_obj, "pos_y")?,
                        Number(0.0),
                        u.get(this, "_objects_static")?,
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "clear_objects", &[u.get(this, "_objects_static")?])?;
        u.send(this, "update_objects", &[])?;
        Ok(Undefined)
    }

    fn set_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = Value::arg(args, 0);
        if u.equals(places, u.get(this, "_frozen")?) {
            return Ok(Undefined);
        }
        u.set(this, "_frozen", places)?;
        if (u.truth(u.get(this, "_data")?)) && (!(u.truth(u.get(this, "_held")?))) {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        Ok(Undefined)
    }

    fn set_revealed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = Value::arg(args, 0);
        if u.equals(places, u.get(this, "_revealed")?) {
            return Ok(Undefined);
        }
        u.set(this, "_revealed", places)?;
        if (u.truth(u.get(this, "_data")?)) && (!(u.truth(u.get(this, "_held")?))) {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        Ok(Undefined)
    }

    fn clear_minimap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut v_inst: Value;

        if u.truth(u.get(this, "_held")?) {
            u.set(this, "_held", u.construct(u.class("HeldUpdates")?, &[])?)?;
        }
        u.set(this, "_data", Null)?;
        u.set(this, "_teamKnown", Flag(false))?;
        u.set(
            this,
            "_objects",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_objects_static",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(this, "_modeObjects", u.list(&[]))?;
        u.set(this, "_exeObjects", u.list(&[]))?;
        u.set(this, "_carrier", Number(-1.0))?;
        u.set(this, "_catchCarriers", u.list(&[]))?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            v_inst = u.at(u.get(this, "_renderers")?, i)?;
            if !u.get(v_inst, "parent")?.missing() {
                u.send(u.get(v_inst, "parent")?, "removeChild", &[v_inst])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "_renderers", u.construct(u.class("Vector")?, &[])?)?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut v_obj: Value;
        let mut tp: Value;

        u.set(this, "_data", value)?;
        let l = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_data", "length"])?) as u32,
        ))) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            v_obj = u.at(u.get(this, "_data")?, i)?;
            if ((u.truth(u.get(this, "_factionWars")?))
                && (!(u.truth(u.get(v_obj, "is_local_player")?))))
                && ((!(u.truth(u.get(this, "_teamKnown")?)))
                    || (u.equals(u.get(v_obj, "team")?, u.get(this, "_my_team")?)))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            tp = u.coerce(u.send(this, "playerIcon", &[v_obj])?, Kind::String);
            if !(u.is(
                u.at(u.get(this, "_objects")?, u.get(v_obj, "player_id")?)?,
                u.cast(u.at(u.get(this, "_icons")?, tp)?, u.class("Class")?),
            )) {
                u.send(
                    this,
                    "registerObject",
                    &[
                        u.get(v_obj, "player_id")?,
                        tp,
                        u.get(v_obj, "player_pos_x")?,
                        u.get(v_obj, "player_pos_y")?,
                        u.get(this, "_objects")?,
                        u.get(v_obj, "type")?,
                    ],
                )?;
            } else {
                u.set(
                    u.cast(
                        u.at(u.get(this, "_objects")?, u.get(v_obj, "player_id")?)?,
                        u.class("survarium.controls.MinimapObjectPlayer")?,
                    ),
                    "type",
                    u.get(v_obj, "type")?,
                )?;
                u.send(
                    this,
                    "updateObjectPos",
                    &[
                        u.get(v_obj, "player_id")?,
                        u.get(v_obj, "player_pos_x")?,
                        u.get(v_obj, "player_pos_y")?,
                        Number(0.0),
                        u.get(this, "_objects")?,
                    ],
                )?;
            }
            u.set(
                u.cast(
                    u.at(u.get(this, "_objects")?, u.get(v_obj, "player_id")?)?,
                    u.class("survarium.controls.MinimapObjectPlayer")?,
                ),
                "carrying",
                {
                    let test = Flag(u.equals(u.get(v_obj, "player_id")?, u.get(this, "_carrier")?));
                    if u.truth(test) {
                        test
                    } else {
                        u.send(this, "catchCarrier", &[u.get(v_obj, "player_id")?])?
                    }
                },
            )?;
            u.set(
                u.cast(
                    u.at(u.get(this, "_objects")?, u.get(v_obj, "player_id")?)?,
                    u.class("survarium.controls.MinimapObjectPlayer")?,
                ),
                "frozen",
                u.send(this, "frozenTeammate", &[v_obj])?,
            )?;
            u.set(
                u.cast(
                    u.at(u.get(this, "_objects")?, u.get(v_obj, "player_id")?)?,
                    u.class("survarium.controls.MinimapObjectPlayer")?,
                ),
                "revealed",
                u.send(this, "revealedEnemy", &[v_obj])?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "clear_objects", &[u.get(this, "_objects")?])?;
        if u.truth(u.get(this, "_namesShown")?) {
            u.send(this, "showNames", &[])?;
        }
        u.send(this, "update_objects", &[])?;
        if u.truth(u.get(this, "_catchBattery")?) {
            u.send(this, "ringCatchCarrier", &[])?;
        }
        Ok(Undefined)
    }

    fn revealed_enemy(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(player, "team")?, u.get(this, "_my_team")?));
            if !u.truth(test) {
                test
            } else {
                u.send(
                    u.get(this, "_revealed")?,
                    "has",
                    &[u.get(player, "player_id")?],
                )?
            }
        })))
    }

    fn frozen_teammate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.equals(u.get(player, "team")?, u.get(this, "_my_team")?));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(player, "is_local_player")?)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.send(
                    u.get(this, "_frozen")?,
                    "has",
                    &[u.get(player, "player_id")?],
                )?
            }
        })))
    }

    fn player_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player = Value::arg(args, 0);

        let ally = Flag(u.equals(u.get(player, "team")?, u.get(this, "_my_team")?));
        if (u.truth(ally)) && (u.truth(u.get(player, "is_local_player")?)) {
            return Ok(u.text("player_local"));
        }
        if (u.truth(ally)) && (u.truth(u.get(player, "is_carrying_item")?)) {
            return Ok(u.coerce(
                if u.equals(u.get(player, "is_squad_player")?, Flag(true)) {
                    u.text("player_carry_squad")
                } else {
                    u.text("player_carry")
                },
                Kind::String,
            ));
        }
        if u.equals(u.get(player, "is_squad_player")?, Flag(true)) {
            return Ok(u.text("player_squad"));
        }
        Ok(u.coerce(
            if u.truth(ally) {
                u.text("player_blue")
            } else {
                u.text("player_red")
            },
            Kind::String,
        ))
    }

    fn clear_objects(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let mut v_inst: Value;
        let mut inst_pos: Value;
        let l: Value;
        let mut i: Value;

        let v_objects = target;
        let mut to_delete = Null;
        {
            let iteration_values = v_objects;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                v_inst = u.at(iteration_values, key_of)?;
                if !(u.truth(u.get(v_inst, "updated")?)) {
                    if !(u.truth(to_delete)) {
                        to_delete = u.list(&[]);
                    }
                    u.send(to_delete, "push", &[u.get(v_inst, "index")?])?;
                    inst_pos = Number(f64::from(u.int(u.send(
                        u.get(this, "_renderers")?,
                        "indexOf",
                        &[v_inst],
                    )?)));
                    if !u.equals(inst_pos, Number(-1.0)) {
                        u.send(
                            u.get(this, "_renderers")?,
                            "splice",
                            &[inst_pos, Number(1.0)],
                        )?;
                    }
                    if u.is(v_inst, u.class("survarium.controls.MinimapObjectBasix")?) {
                        u.send(u.get(this, "minimap")?, "removeChild", &[v_inst])?;
                    } else {
                        u.send(
                            u.path(this, &["minimap", "_players"])?,
                            "removeChild",
                            &[v_inst],
                        )?;
                    }
                }
            }
        }
        if u.truth(to_delete) {
            l = Number(f64::from(u.int(u.get(to_delete, "length")?) as u32));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.remove(v_objects, u.at(to_delete, i)?)?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Undefined)
    }

    fn angle_diff(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let a = Number(f64::from(u.int(Value::arg(args, 0))));
        let n = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut angle = Number(f64::from(u.int(Number((u.number(a)) - (u.number(n))))));
        if u.compare(angle, Number(180.0), Comparison::Greater) {
            angle = Number(f64::from(u.int(Number((u.number(angle)) - (360.0)))));
        } else if u.compare(angle, Number(-180.0), Comparison::Less) {
            angle = Number(f64::from(u.int(u.plus(angle, Number(360.0)))));
        }
        Ok(Number(f64::from(u.int(angle))))
    }

    fn get_center_player(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_centerPlayer")?)))
    }

    fn set_center_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_centerPlayer", value)?;
        Ok(Undefined)
    }

    fn get_minimap_rotation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["minimap", "rotation"])?)))
    }

    fn set_minimap_rotation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if !u.equals(Number(f64::from(u.int(value))), u.get(this, "_turn")?) {
            u.set(
                u.get(this, "minimap")?,
                "rotation",
                Number(f64::from(u.int(value))),
            )?;
            u.set(
                u.get(this, "compass_border")?,
                "rotation",
                u.path(this, &["minimap", "rotation"])?,
            )?;
            u.set(this, "_turn", Number(f64::from(u.int(value))))?;
        }
        u.send(this, "update_objectsRotation", &[])?;
        Ok(Undefined)
    }

    fn get_player_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_px")?)) / (u.number(u.get(this, "_cx")?)),
        ))
    }

    fn set_player_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_x = Number(u.number(Value::arg(args, 0)));
        u.set(
            this,
            "_px",
            Number((u.number(v_x)) * (u.number(u.get(this, "_cx")?))),
        )?;
        u.send(this, "update_objects", &[])?;
        Ok(Undefined)
    }

    fn get_player_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_py")?)) / (u.number(u.get(this, "_cy")?)),
        ))
    }

    fn set_player_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_y = Number(u.number(Value::arg(args, 0)));
        u.set(
            this,
            "_py",
            Number((u.number(v_y)) * (u.number(u.get(this, "_cy")?))),
        )?;
        u.send(this, "update_objects", &[])?;
        Ok(Undefined)
    }

    fn set_rotable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_rotable", value)?;
        if !(u.truth(value)) {
            u.set(this, "minimapRotation", Number(0.0))?;
        }
        Ok(Undefined)
    }

    fn set_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        if !(u.truth(u.at(u.get(this, "_minimapProps")?, u.get(value, "map")?)?)) {
            u.set(value, "map", u.text("level_09"))?;
        }
        let v_obj: Value = if u.truth(u.at(u.get(this, "_minimapProps")?, u.get(value, "map")?)?) {
            u.at(u.get(this, "_minimapProps")?, u.get(value, "map")?)?
        } else {
            u.at(u.get(this, "_minimapProps")?, u.text("default"))?
        };
        u.set(
            this,
            "_map_sx",
            Number((u.number(u.get(v_obj, "size")?)) * (2.0)),
        )?;
        u.set(
            this,
            "_map_sy",
            Number((u.number(u.get(v_obj, "size")?)) * (2.0)),
        )?;
        let map_class = u.at(
            u.get(u.class("survarium.controls.Minimap")?, "MAP_CLASSES")?,
            u.get(value, "map")?,
        )?;
        if !(u.is(
            u.get(u.class("survarium.controls.Minimap")?, "currentMap")?,
            map_class,
        )) {
            u.set(
                u.class("survarium.controls.Minimap")?,
                "currentMap",
                u.construct(map_class, &[])?,
            )?;
        }
        let v_mapb = u.get(u.class("survarium.controls.Minimap")?, "currentMap")?;
        u.set(
            this,
            "_cx",
            Number((u.number(u.get(v_mapb, "width")?)) / (u.number(u.get(this, "_map_sx")?))),
        )?;
        u.set(
            this,
            "_cy",
            Number((u.number(u.get(v_mapb, "height")?)) / (u.number(u.get(this, "_map_sy")?))),
        )?;

        u.set(
            this,
            "_map_ox",
            Number(
                ((u.number(u.get(v_obj, "posX")?)) - (u.number(u.get(v_obj, "size")?)))
                    * (u.number(u.get(this, "_cx")?)),
            ),
        )?;
        u.set(
            this,
            "_map_oy",
            Number(
                ((-(u.number(u.get(v_obj, "posY")?))) - (u.number(u.get(v_obj, "size")?)))
                    * (u.number(u.get(this, "_cy")?)),
            ),
        )?;

        let max_map_size = Number(f64::from(u.int(Number(610.0))));
        let max_size = Number(f64::from(u.int(Number(
            (u.number(u.send(
                u.class("Math")?,
                "sqrt",
                &[u.plus(
                    Number((u.number(max_map_size)) * (u.number(max_map_size))),
                    Number((u.number(max_map_size)) * (u.number(max_map_size))),
                )],
            )?)) * (2.0),
        ))));
        if u.truth(u.get(this, "sizeBitmap")?) {
            u.set(u.get(this, "sizeBitmap")?, "width", max_size)?;
            u.set(u.get(this, "sizeBitmap")?, "height", max_size)?;
        }
        if u.path(this, &["_mapBitmap", "bitmapData"])? != v_mapb {
            u.set(this, "_mapVisibleRectangle", Null)?;
            u.set(u.get(this, "_mapBitmap")?, "bitmapData", v_mapb)?;
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.controls.Minimap")?, "MAP_LOADED")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_has_map(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            !u.path(this, &["_mapBitmap", "bitmapData"])?.missing(),
        ))
    }

    fn get_map_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["_mapBitmap", "bitmapData"])?)) {
            return u.construct(u.class("Point")?, &[]);
        }
        u.construct(
            u.class("Point")?,
            &[
                u.path(this, &["_mapBitmap", "bitmapData", "width"])?,
                u.path(this, &["_mapBitmap", "bitmapData", "height"])?,
            ],
        )
    }

    fn get_visible_rectangle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let bitmap = u.path(this, &["_mapBitmap", "bitmapData"])?;
        if (u.get(this, "_mapVisibleRectangle")?.missing()) && (!bitmap.missing()) {
            u.set(
                this,
                "_mapVisibleRectangle",
                u.send(
                    bitmap,
                    "getColorBoundsRect",
                    &[Number(16777215.0), Number(0.0), Flag(false)],
                )?,
            )?;
            if u.equals(
                u.path(this, &["_mapVisibleRectangle", "width"])?,
                Number(0.0),
            ) {
                u.set(this, "_mapVisibleRectangle", u.get(bitmap, "rect")?)?;
            }
        }
        u.get(this, "_mapVisibleRectangle")
    }

    fn update_player_pos(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pos_x = Number(u.number(Value::arg(args, 0)));
        let pos_y = Number(u.number(Value::arg(args, 1)));
        let rot = Number(u.number(Value::arg(args, 2)));
        let team = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(23.0))) as u32,
        ));

        if u.truth(u.get(this, "_held")?) {
            u.send(
                u.get(this, "_held")?,
                "keepLocal",
                &[pos_x, pos_y, rot, team],
            )?;
            return Ok(Undefined);
        }
        let changed = Flag(u.truth({
            let test = Flag(!(u.truth(u.get(this, "_teamKnown")?)));
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "_my_team")?, team))
            }
        }));
        u.set(this, "_my_team", team)?;
        u.set(
            this,
            "_teamKnown",
            Flag(u.compare(team, Number(1.0), Comparison::LessEqual)),
        )?;
        if ((u.truth(u.get(this, "_factionWars")?)) && (u.truth(changed)))
            && (u.truth(u.get(this, "_data")?))
        {
            u.send(this, "setData", &[u.get(this, "_data")?])?;
        }
        if u.truth(u.get(this, "_centerPlayer")?) {
            u.set(
                this,
                "_px",
                Number((u.number(pos_x)) * (u.number(u.get(this, "_cx")?))),
            )?;
            u.set(
                this,
                "_py",
                Number((u.number(pos_y)) * (u.number(u.get(this, "_cy")?))),
            )?;
        } else {
            u.send(
                this,
                "placeArrow",
                &[
                    u.plus(
                        Number(-(u.number(u.get(this, "_map_ox")?))),
                        Number((u.number(pos_x)) * (u.number(u.get(this, "_cx")?))),
                    ),
                    u.plus(
                        Number(-(u.number(u.get(this, "_map_oy")?))),
                        Number((u.number(pos_y)) * (u.number(u.get(this, "_cy")?))),
                    ),
                ],
            )?;
            u.set(
                this,
                "_px",
                Number((u.number(pos_x)) * (u.number(u.get(this, "_cx")?))),
            )?;
            u.set(
                this,
                "_py",
                Number((u.number(pos_y)) * (u.number(u.get(this, "_cy")?))),
            )?;
        }
        if u.truth(u.get(this, "_rotable")?) {
            u.set(
                this,
                "minimapRotation",
                Number((u.number(rot)) * (u.number(u.get(this, "to_dir")?))),
            )?;
        } else {
            u.send(
                this,
                "turnArrow",
                &[Number(
                    (-(u.number(rot))) * (u.number(u.get(this, "to_dir")?)),
                )],
            )?;
        }
        u.send(this, "update_objects", &[])?;
        Ok(Undefined)
    }

    fn place_arrow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        if !u.equals(x, u.get(this, "_arrowX")?) {
            u.set(u.path(this, &["minimap", "player"])?, "x", x)?;
            u.set(this, "_arrowX", x)?;
        }
        if !u.equals(y, u.get(this, "_arrowY")?) {
            u.set(u.path(this, &["minimap", "player"])?, "y", y)?;
            u.set(this, "_arrowY", y)?;
        }
        Ok(Undefined)
    }

    fn turn_arrow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rotation = Number(u.number(Value::arg(args, 0)));
        if !u.equals(rotation, u.get(this, "_arrowTurn")?) {
            u.set(u.path(this, &["minimap", "player"])?, "rotation", rotation)?;
            u.set(this, "_arrowTurn", rotation)?;
        }
        Ok(Undefined)
    }

    fn place_ground(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        if !u.equals(x, u.get(this, "_groundX")?) {
            u.set(u.path(this, &["minimap", "map_ground"])?, "x", x)?;
            u.set(this, "_groundX", x)?;
        }
        if !u.equals(y, u.get(this, "_groundY")?) {
            u.set(u.path(this, &["minimap", "map_ground"])?, "y", y)?;
            u.set(this, "_groundY", y)?;
        }
        Ok(Undefined)
    }

    fn update_objects_rotation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut v_inst: Value;
        let mut turn: Value;

        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.truth(u.at(u.get(this, "_renderers")?, i)?) {
                v_inst = u.at(u.get(this, "_renderers")?, i)?;
                turn = Number(u.number(u.plus(
                    Number(-(u.number(u.path(this, &["minimap", "rotation"])?))),
                    u.get(v_inst, "rotation_value")?,
                )));
                if !u.equals(turn, u.get(v_inst, "turned")?) {
                    u.set(v_inst, "rotation", turn)?;
                    u.set(v_inst, "turned", turn)?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            this,
            "turnArrow",
            &[Number(-(u.number(u.path(this, &["minimap", "rotation"])?)))],
        )?;
        Ok(Undefined)
    }

    fn update_object_pos(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let pos_x = Number(u.number(Value::arg(args, 1)));
        let pos_y = Number(u.number(Value::arg(args, 2)));
        let rot = Number(u.number(Value::arg(args, 3)));
        let target = Value::arg(args, 4);

        let v_objects = target;
        let v_inst = u.at(v_objects, v_id)?;
        u.set(v_inst, "xx", pos_x)?;
        u.set(v_inst, "yy", pos_y)?;
        u.set(
            v_inst,
            "rotation_value",
            Number((-(u.number(rot))) * (u.number(u.get(this, "to_dir")?))),
        )?;
        u.set(v_inst, "updated", Flag(true))?;
        Ok(Undefined)
    }

    fn point_direction(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let x1 = Number(u.number(Value::arg(args, 0)));
        let y1 = Number(u.number(Value::arg(args, 1)));
        let x2 = Number(u.number(Value::arg(args, 2)));
        let y2 = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "atan2",
            &[
                Number((u.number(y1)) - (u.number(y2))),
                Number((u.number(x2)) - (u.number(x1))),
            ],
        )?)))
    }

    fn len_x(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let len = Number(u.number(Value::arg(args, 0)));
        let dir = Number(u.number(Value::arg(args, 1)));
        Ok(Number(
            (-(u.number(len))) * (u.number(u.send(u.class("Math")?, "cos", &[dir])?)),
        ))
    }

    fn len_y(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let len = Number(u.number(Value::arg(args, 0)));
        let dir = Number(u.number(Value::arg(args, 1)));
        Ok(Number(
            (u.number(len)) * (u.number(u.send(u.class("Math")?, "sin", &[dir])?)),
        ))
    }

    fn point_distance(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let x1 = Number(u.number(Value::arg(args, 0)));
        let y1 = Number(u.number(Value::arg(args, 1)));
        let x2 = Number(u.number(Value::arg(args, 2)));
        let y2 = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(u.plus(
            Number(((u.number(x1)) - (u.number(x2))) * ((u.number(x1)) - (u.number(x2)))),
            Number(((u.number(y1)) - (u.number(y2))) * ((u.number(y1)) - (u.number(y2)))),
        ))))
    }

    fn update_objects(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut v_inst: Value;
        let mut v_dir: Value;
        let mut place_x: Value;
        let mut place_y: Value;

        if u.truth(u.get(this, "_centerPlayer")?) {
            u.send(
                this,
                "placeGround",
                &[
                    u.plus(
                        Number(-(u.number(u.get(this, "_px")?))),
                        u.get(this, "_map_ox")?,
                    ),
                    u.plus(
                        Number(-(u.number(u.get(this, "_py")?))),
                        u.get(this, "_map_oy")?,
                    ),
                ],
            )?;
        } else {
            u.send(this, "placeGround", &[Number(0.0), Number(0.0)])?;
        }
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            v_inst = u.at(u.get(this, "_renderers")?, i)?;
            if u.truth(u.get(this, "_centerPlayer")?) {
                place_x = Number(
                    ((u.number(u.get(v_inst, "xx")?)) * (u.number(u.get(this, "_cx")?)))
                        - (u.number(u.get(this, "_px")?)),
                );
                place_y = Number(
                    ((u.number(u.get(v_inst, "yy")?)) * (u.number(u.get(this, "_cy")?)))
                        - (u.number(u.get(this, "_py")?)),
                );
            } else {
                place_x = Number(u.number(u.plus(
                    Number(-(u.number(u.get(this, "_map_ox")?))),
                    Number((u.number(u.get(v_inst, "xx")?)) * (u.number(u.get(this, "_cx")?))),
                )));
                place_y = Number(u.number(u.plus(
                    Number(-(u.number(u.get(this, "_map_oy")?))),
                    Number((u.number(u.get(v_inst, "yy")?)) * (u.number(u.get(this, "_cy")?))),
                )));
            }
            u.set(v_inst, "updated", Flag(false))?;
            if (!u.equals(place_x, u.get(v_inst, "placedX")?))
                || (!u.equals(place_y, u.get(v_inst, "placedY")?))
            {
                u.set(v_inst, "x", place_x)?;
                u.set(v_inst, "y", place_y)?;
                if u.truth(u.get(this, "_centerPlayer")?)
                    && (u.is(v_inst, u.class("survarium.controls.MinimapObjectBasix")?))
                    && (u.compare(
                        u.send(
                            this,
                            "point_distance",
                            &[
                                u.get(v_inst, "x")?,
                                u.get(v_inst, "y")?,
                                Number(0.0),
                                Number(0.0),
                            ],
                        )?,
                        Number(11025.0),
                        Comparison::Greater,
                    ))
                {
                    v_dir = Number(u.number(u.send(
                        this,
                        "point_direction",
                        &[
                            u.get(v_inst, "x")?,
                            u.get(v_inst, "y")?,
                            Number(0.0),
                            Number(0.0),
                        ],
                    )?));
                    u.set(v_inst, "x", u.send(this, "len_x", &[Number(105.0), v_dir])?)?;
                    u.set(v_inst, "y", u.send(this, "len_y", &[Number(105.0), v_dir])?)?;
                }
                u.set(v_inst, "placedX", place_x)?;
                u.set(v_inst, "placedY", place_y)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn change_object(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let v_inst = u.at(u.get(this, "_objects")?, v_id)?;
        if u.is(v_inst, u.class("survarium.controls.MinimapObjectBasix")?) {
            u.send(u.get(this, "minimap")?, "removeChild", &[v_inst])?;
        } else {
            u.send(
                u.path(this, &["minimap", "_players"])?,
                "removeChild",
                &[v_inst],
            )?;
        }
        Ok(Undefined)
    }

    fn register_object(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let type_nm = u.coerce(Value::arg(args, 1), Kind::String);
        let pos_x = Number(u.number(Value::arg(args, 2)));
        let pos_y = Number(u.number(Value::arg(args, 3)));
        let target = Value::arg(args, 4);
        let player_class = Number(f64::from(
            u.int(args.get(5).copied().unwrap_or(Number(-1.0))),
        ));
        let pos: Value;

        let v_objects = target;
        let type_ = u.at(u.get(this, "_icons")?, type_nm)?;
        if !(u.is(type_, u.class("Class")?)) {
            return Err(Fault::Rejected);
        }
        let mut v_inst = u.at(v_objects, v_id)?;
        if u.truth(v_inst) {
            pos = Number(f64::from(u.int(u.send(
                u.get(this, "_renderers")?,
                "indexOf",
                &[v_inst],
            )?)));
            if !u.equals(pos, Number(-1.0)) {
                u.send(u.get(this, "_renderers")?, "splice", &[pos, Number(1.0)])?;
            }
            u.remove(v_objects, v_id)?;
            if u.is(v_inst, u.class("survarium.controls.MinimapObjectBasix")?) {
                u.send(u.get(this, "minimap")?, "removeChild", &[v_inst])?;
            } else {
                u.send(
                    u.path(this, &["minimap", "_players"])?,
                    "removeChild",
                    &[v_inst],
                )?;
            }
        }
        v_inst = u.construct(type_, &[])?;
        u.set(v_inst, "index", v_id)?;
        u.set(v_inst, "updated", Flag(true))?;
        u.send(u.get(this, "_renderers")?, "push", &[v_inst])?;
        u.set(
            v_inst,
            "x",
            Number(
                ((u.number(pos_x)) * (u.number(u.get(this, "_cx")?)))
                    - (u.number(u.get(this, "_px")?)),
            ),
        )?;
        u.set(
            v_inst,
            "y",
            Number(
                ((u.number(pos_y)) * (u.number(u.get(this, "_cy")?)))
                    - (u.number(u.get(this, "_py")?)),
            ),
        )?;
        u.set(v_inst, "xx", pos_x)?;
        u.set(v_inst, "yy", pos_y)?;
        u.put(v_objects, v_id, v_inst)?;
        if u.is(v_inst, u.class("survarium.controls.MinimapObjectPlayer")?) {
            u.set(
                u.cast(v_inst, u.class("survarium.controls.MinimapObjectPlayer")?),
                "type",
                player_class,
            )?;
        }
        if u.is(v_inst, u.class("survarium.controls.MinimapObjectBasix")?) {
            u.send(u.get(this, "minimap")?, "addChild", &[v_inst])?;
        } else {
            u.send(
                u.path(this, &["minimap", "_players"])?,
                "addChild",
                &[v_inst],
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MAP_LOADED", u.text("minimapMapLoaded"))?;
        u.set(
            this,
            "MAP_CLASSES",
            u.record(&[
                ("level_01", u.class("minimap_rudnya")?),
                ("level_02", u.class("minimap_school")?),
                ("level_03", u.class("minimap_base")?),
                ("level_04", u.class("minimap_zavod")?),
                ("test", u.class("minimap_base")?),
                ("level_03_evn", u.class("minimap_base")?),
                ("level_03_rain", u.class("minimap_base")?),
                ("level_05", u.class("minimap_fort")?),
                ("level_06", u.class("Map_06")?),
                ("level_07", u.class("Map_07")?),
                ("level_08", u.class("Map_08")?),
                ("level_09", u.class("Map_09")?),
                ("v032a_level_09", u.class("Map_09")?),
                ("v044a_level_09", u.class("minimap_v044a_level_09")?),
                ("v021d_level_03", u.class("minimap_v021d_level_03")?),
                ("v021d_level_05", u.class("minimap_v021d_level_05")?),
                ("v021d_level_06", u.class("minimap_v021d_level_06")?),
                ("v011e_level_04", u.class("minimap_zv11e")?),
                ("v011e_level_03", u.class("minimap_bv11")?),
                ("cs_mp_bath", u.class("minimap_cs_mp_bath")?),
                ("cs_mp_military_1", u.class("minimap_cs_mp_military_1")?),
                ("cs_training_camp", u.class("minimap_cs_training_camp")?),
                ("cs_mp_rembasa", u.class("minimap_cs_mp_rembasa")?),
                ("soc_ug_station", u.class("minimap_soc_ug_station")?),
                ("soc_ug_depository", u.class("minimap_soc_ug_depository")?),
                ("cs_mp_firestation", u.class("minimap_cs_mp_firestation")?),
                ("cop_close_combat", u.class("minimap_cop_close_combat")?),
                ("level_21", u.class("minimap_shooting_range")?),
            ]),
        )?;
        u.set(this, "RESEARCH_ID", Number(28672.0))?;
        u.set(this, "HUNT_BASE_ID", Number(28928.0))?;
        u.set(this, "HUNT_ARTEFACT_ID", Number(28944.0))?;
        u.set(this, "CATCH_BATTERY_ID", Number(28960.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "to_dir", Number(57.29577951308232))?;
        u.set(this, "_cx", Number(1.0))?;
        u.set(this, "_cy", Number(1.0))?;
        u.set(this, "_px", Number(0.0))?;
        u.set(this, "_py", Number(0.0))?;
        u.set(
            this,
            "_icons",
            u.record(&[
                ("base", u.class("Base")?),
                ("base_highlighted", u.class("BaseHighlighted")?),
                ("base_enemy", u.class("BaseEnemy")?),
                ("artifact", u.class("ArtifactArrow")?),
                ("container", u.class("ArtifactArrow")?),
                ("flag", u.class("Flag")?),
                ("player_blue", u.class("PlayerBlue")?),
                ("player_red", u.class("PlayerRed")?),
                ("player_squad", u.class("PlayerSquad")?),
                ("player_carry", u.class("PlayerCarry")?),
                ("player_carry_squad", u.class("PlayerSquadCarry")?),
                ("player_local", u.class("PlayerLocal")?),
                ("battery_spawn", u.class("SpawnIcon")?),
                ("resupply", u.class("ResupplyIcon")?),
                (
                    "research_point",
                    u.class("survarium.controls.ResearchMinimapPoint")?,
                ),
                (
                    "artefact_hunt_artefact",
                    u.class("survarium.controls.ArtefactMinimapPoint")?,
                ),
            ]),
        )?;
        u.set(
            this,
            "_objects",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_objects_static",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(this, "_my_team", Number(1.0))?;
        u.set(this, "_renderers", u.construct(u.class("Vector")?, &[])?)?;
        u.set(this, "_mapBitmap", u.construct(u.class("Bitmap")?, &[])?)?;
        u.set(this, "_minimapProps", u.construct(u.class("Object")?, &[])?)?;
        u.set(this, "_centerPlayer", Flag(true))?;
        u.set(this, "_modeObjects", u.list(&[]))?;
        u.set(this, "_exeObjects", u.list(&[]))?;
        u.set(this, "_catchCarriers", u.list(&[]))?;
        u.set(this, "_carrier", Number(-1.0))?;
        u.set(
            this,
            "_frozen",
            u.get(u.class("survarium.modes.FrozenPlaces")?, "NONE")?,
        )?;
        u.set(
            this,
            "_revealed",
            u.get(u.class("survarium.modes.RevealedPlaces")?, "NONE")?,
        )?;
        u.set(this, "_names", u.record(&[]))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.send(
            u.path(this, &["minimap", "map_ground"])?,
            "addChild",
            &[u.get(this, "_mapBitmap")?],
        )?;
        u.set(u.path(this, &["minimap", "map_ground"])?, "y", Number(0.0))?;
        u.put(
            u.get(this, "_minimapProps")?,
            u.text("default"),
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(-256.0)),
                ("posY", Number(-256.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_01",
            u.record(&[
                ("size", Number(130.0)),
                ("posX", Number(12.558)),
                ("posY", Number(-25.774)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_02",
            u.record(&[
                ("size", Number(110.0)),
                ("posX", Number(21.079)),
                ("posY", Number(105.098)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_03",
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(14.0)),
                ("posY", Number(-42.196)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_04",
            u.record(&[
                ("size", Number(115.0)),
                ("posX", Number(15.0)),
                ("posY", Number(43.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v011e_level_04",
            u.record(&[
                ("size", Number(140.0)),
                ("posX", Number(23.302)),
                ("posY", Number(43.049)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v011e_level_03",
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(14.23)),
                ("posY", Number(-42.196)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cs_mp_bath",
            u.record(&[
                ("size", Number(73.143)),
                ("posX", Number(-7.02)),
                ("posY", Number(15.03)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cs_mp_military_1",
            u.record(&[
                ("size", Number(141.527)),
                ("posX", Number(-5.845)),
                ("posY", Number(12.13)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cs_training_camp",
            u.record(&[
                ("size", Number(79.709)),
                ("posX", Number(18.685)),
                ("posY", Number(6.53)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cs_mp_rembasa",
            u.record(&[
                ("size", Number(89.164)),
                ("posX", Number(2.285)),
                ("posY", Number(-7.7)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "soc_ug_station",
            u.record(&[
                ("size", Number(139.055)),
                ("posX", Number(170.25)),
                ("posY", Number(-53.8)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "soc_ug_depository",
            u.record(&[
                ("size", Number(73.143)),
                ("posX", Number(30.285)),
                ("posY", Number(6.97)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cs_mp_firestation",
            u.record(&[
                ("size", Number(73.143)),
                ("posX", Number(-8.48)),
                ("posY", Number(14.84)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "cop_close_combat",
            u.record(&[
                ("size", Number(73.143)),
                ("posX", Number(-418.415)),
                ("posY", Number(-355.897)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_21",
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(-38.0)),
                ("posY", Number(4.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_05",
            u.record(&[
                ("size", Number(90.0)),
                ("posX", Number(-1.096)),
                ("posY", Number(-14.211)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_06",
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(30.0)),
                ("posY", Number(109.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_07",
            u.record(&[
                ("size", Number(100.0)),
                ("posX", Number(0.0)),
                ("posY", Number(0.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_08",
            u.record(&[
                ("size", Number(92.0)),
                ("posX", Number(0.0)),
                ("posY", Number(35.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_09",
            u.record(&[
                ("size", Number(140.0)),
                ("posX", Number(0.0)),
                ("posY", Number(-5.0)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v032a_level_09",
            u.path(this, &["_minimapProps", "level_09"])?,
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v044a_level_09",
            u.path(this, &["_minimapProps", "level_09"])?,
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v021d_level_03",
            u.path(this, &["_minimapProps", "level_03"])?,
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v021d_level_05",
            u.record(&[
                ("size", Number(90.0)),
                ("posX", Number(-10.0)),
                ("posY", Number(-14.211)),
            ]),
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "v021d_level_06",
            u.path(this, &["_minimapProps", "level_06"])?,
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_03_rain",
            u.path(this, &["_minimapProps", "level_03"])?,
        )?;
        u.set(
            u.get(this, "_minimapProps")?,
            "level_03_evn",
            u.path(this, &["_minimapProps", "level_03"])?,
        )?;
        Ok(Undefined)
    }
}

pub mod minimap_object {
    use super::*;
    pub const MINIMAP_OBJECT: Panel = Panel {
        name: "survarium.controls.MinimapObject",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("xx", Kind::Number),
            Field("yy", Kind::Number),
            Field("rotation_value", Kind::Number),
            Field("index", Kind::Int),
            Field("updated", Kind::Boolean),
            Field("placedX", Kind::Number),
            Field("placedY", Kind::Number),
            Field("turned", Kind::Number),
        ],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "xx", Number(0.0))?;
        u.set(this, "yy", Number(0.0))?;
        u.set(this, "rotation_value", Number(0.0))?;
        u.base_init(this, "MovieClip", &[])?;
        Ok(Undefined)
    }
}

pub const MINIMAP_OBJECT_BASIX: Panel = Panel {
    name: "survarium.controls.MinimapObjectBasix",
    base: "survarium.controls.MinimapObject",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod minimap_object_player {
    use super::*;
    pub const MINIMAP_OBJECT_PLAYER: Panel = Panel {
        name: "survarium.controls.MinimapObjectPlayer",
        base: "survarium.controls.MinimapObject",
        interfaces: &[],
        shared: &[
            Field("NAME_SIZE", Kind::Int),
            Field("_nameFormat", Kind::Reference),
            Field("_nameEmbedded", Kind::Boolean),
            Method("makeLabel", make_label),
        ],
        instance: &[
            Field("_type", Kind::Int),
            Field("_label", Kind::Reference),
            Field("_ring", Kind::Reference),
            Field("_revealedMark", Kind::Reference),
            Field("_ownGlyph", Kind::Reference),
            Write("type", set_type),
            Write("frozen", set_frozen),
            Read("frozen", get_frozen),
            Read("glyph", get_glyph),
            Write("carrying", set_carrying),
            Read("carrying", get_carrying),
            Write("revealed", set_revealed),
            Read("revealed", get_revealed),
            Method("placeLabel", place_label),
            Method("showName", show_name),
            Method("paintLabel", paint_label),
            Read("nameColor", get_name_color),
            Read("shownName", get_shown_name),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.equals(value, u.get(this, "_type")?) {
            return Ok(Undefined);
        }
        let frozen = Flag(u.truth(u.get(this, "frozen")?));
        u.set(this, "frozen", Flag(false))?;
        u.send(this, "gotoAndStop", &[value])?;
        u.set(this, "_type", value)?;
        u.set(this, "frozen", frozen)?;
        Ok(Undefined)
    }

    fn set_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        if u.equals(value, u.get(this, "frozen")?) {
            return Ok(Undefined);
        }
        let glyph = u.get(this, "glyph")?;
        if glyph.missing() {
            return Ok(Undefined);
        }
        if u.truth(value) {
            u.set(
                this,
                "_ownGlyph",
                u.path(glyph, &["transform", "colorTransform"])?,
            )?;
            u.set(
                u.get(glyph, "transform")?,
                "colorTransform",
                u.send(u.class("survarium.modes.FrozenPlaces")?, "tint", &[])?,
            )?;
        } else {
            u.set(
                u.get(glyph, "transform")?,
                "colorTransform",
                u.get(this, "_ownGlyph")?,
            )?;
            u.set(this, "_ownGlyph", Null)?;
        }
        u.send(this, "paintLabel", &[])?;
        Ok(Undefined)
    }

    fn get_frozen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_ownGlyph")?.missing()))
    }

    fn get_glyph(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut glyph = Null;
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.get(u.send(this, "getChildAt", &[i])?, "name")?,
                u.text("renderer"),
            ) {
                glyph = u.send(this, "getChildAt", &[i])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(glyph)
    }

    fn set_carrying(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(
            this,
            "_ring",
            u.send(
                u.class("survarium.controls.CarryRing")?,
                "update",
                &[this, u.get(this, "_ring")?, value],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_carrying(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_ring")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_ring", "parent"])?, this))
            }
        })))
    }

    fn set_revealed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "revealed")?) {
            return Ok(Undefined);
        }
        if u.truth(value) {
            u.set(
                this,
                "_revealedMark",
                u.construct(u.class("survarium.controls.RevealedMark")?, &[])?,
            )?;
            u.send(
                this,
                "addChildAt",
                &[u.get(this, "_revealedMark")?, Number(0.0)],
            )?;
        } else {
            u.send(this, "removeChild", &[u.get(this, "_revealedMark")?])?;
            u.set(this, "_revealedMark", Null)?;
        }
        if (u.truth(u.get(this, "_label")?))
            && (u.equals(u.path(this, &["_label", "parent"])?, this))
        {
            u.send(this, "placeLabel", &[])?;
        }
        Ok(Undefined)
    }

    fn get_revealed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_revealedMark")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_revealedMark", "parent"])?, this))
            }
        })))
    }

    fn place_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut icon = u.construct(u.class("Rectangle")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(u.send(this, "getChildAt", &[i])?, u.get(this, "_label")?) {
                icon = u.send(
                    icon,
                    "union",
                    &[u.send(u.send(this, "getChildAt", &[i])?, "getBounds", &[this])?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            u.get(this, "_label")?,
            "x",
            Number((-(u.number(u.path(this, &["_label", "width"])?))) / (2.0)),
        )?;
        u.set(
            u.get(this, "_label")?,
            "y",
            u.plus(
                Number(
                    (u.number(u.get(icon, "top")?))
                        - (u.number(u.path(this, &["_label", "height"])?)),
                ),
                Number(2.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn show_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        if name.missing() {
            if u.truth(u.get(this, "_label")?) {
                u.set(u.get(this, "_label")?, "visible", Flag(false))?;
            }
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_label")?)) {
            u.set(
                this,
                "_label",
                u.send(
                    u.class("survarium.controls.MinimapObjectPlayer")?,
                    "makeLabel",
                    &[],
                )?,
            )?;
            u.send(this, "paintLabel", &[])?;
        }
        if (!u.equals(u.path(this, &["_label", "text"])?, name))
            || (!u.equals(u.path(this, &["_label", "parent"])?, this))
        {
            if u.equals(u.path(this, &["_label", "parent"])?, this) {
                u.send(this, "removeChild", &[u.get(this, "_label")?])?;
            }
            u.set(u.get(this, "_label")?, "text", name)?;
            u.send(this, "placeLabel", &[])?;
            u.send(this, "addChild", &[u.get(this, "_label")?])?;
        }
        u.set(u.get(this, "_label")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn paint_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_label")?)) {
            return Ok(Undefined);
        }
        let format = u.path(this, &["_label", "defaultTextFormat"])?;
        u.set(
            format,
            "color",
            if u.truth(u.get(this, "frozen")?) {
                Number(6734591.0)
            } else {
                u.get(this, "nameColor")?
            },
        )?;
        u.set(u.get(this, "_label")?, "defaultTextFormat", format)?;
        u.set(
            u.get(this, "_label")?,
            "textColor",
            Number(f64::from(u.int(u.get(format, "color")?) as u32)),
        )?;
        Ok(Undefined)
    }

    fn get_name_color(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(16777215.0)) as u32)))
    }

    fn get_shown_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if (u.truth(u.get(this, "_label")?)) && (u.truth(u.path(this, &["_label", "visible"])?))
            {
                u.path(this, &["_label", "text"])?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn make_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let source: Value;
        let label = u.construct(u.class("TextField")?, &[])?;
        if !(u.truth(u.get(this, "_nameFormat")?)) {
            source = u.get(
                u.construct(u.class("FixedTextPlayerName")?, &[])?,
                "textField",
            )?;
            u.set(
                this,
                "_nameFormat",
                if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
                    u.send(source, "getTextFormat", &[])?
                } else {
                    u.get(source, "defaultTextFormat")?
                },
            )?;
            u.set(
                u.get(this, "_nameFormat")?,
                "size",
                u.get(this, "NAME_SIZE")?,
            )?;
            u.set(u.get(this, "_nameFormat")?, "color", Number(16777215.0))?;
            u.set(u.get(this, "_nameFormat")?, "align", u.text("left"))?;
            u.set(this, "_nameEmbedded", u.get(source, "embedFonts")?)?;
        }
        u.set(label, "defaultTextFormat", u.get(this, "_nameFormat")?)?;
        u.set(label, "embedFonts", u.get(this, "_nameEmbedded")?)?;
        u.set(label, "selectable", Flag(false))?;
        u.set(label, "mouseEnabled", Flag(false))?;
        u.set(label, "multiline", Flag(false))?;
        u.set(label, "wordWrap", Flag(false))?;
        u.set(
            label,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            label,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    Number(0.0),
                    Number(0.9),
                    Number(3.0),
                    Number(3.0),
                    Number(4.0),
                ],
            )?]),
        )?;
        Ok(label)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME_SIZE", Number(13.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_type", Number(-1.0))?;
        u.base_init(this, "survarium.controls.MinimapObject", &[])?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }
}

pub mod perf_readout {
    use super::*;
    pub const PERF_READOUT: Panel = Panel {
        name: "survarium.controls.PerfReadout",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("TEXT_SIZE", Kind::Number),
            Field("LABEL_SIZE", Kind::Number),
            Field("PADDING", Kind::Number),
            Field("TEXT", Kind::Uint),
            Field("LIMIT", Kind::Uint),
            Field("WORST", Kind::Uint),
            Field("LIMITS", Kind::Reference),
            Field("NONE", Kind::Uint),
            Field("GPU", Kind::Uint),
            Field("CPU", Kind::Uint),
            Field("NEITHER", Kind::Uint),
            Field("COLOURS", Kind::Reference),
            Field("SECONDS", Kind::Int),
            Field("BAR", Kind::Number),
            Field("SCALE_MS", Kind::Number),
            Field("LINES_MS", Kind::Reference),
            Method("field", field),
            Method("limitText", limit_text),
            Method("tenths", tenths),
            Method("gigabytes", gigabytes),
        ],
        instance: &[
            Field("_field", Kind::Reference),
            Field("_graph", Kind::Reference),
            Field("_labels", Kind::Reference),
            Field("_worst", Kind::Reference),
            Field("_fps", Kind::Reference),
            Field("_limit", Kind::Reference),
            Field("_next", Kind::Int),
            Field("_count", Kind::Int),
            Method("update", update),
            Method("worstSlot", worst_slot),
            Method("colour", colour),
            Method("drawGraph", draw_graph),
            Read("text", get_text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));

        let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
        let format = if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        u.set(format, "size", size)?;
        u.set(format, "color", u.get(this, "TEXT")?)?;
        u.set(format, "align", u.text("left"))?;
        u.set(format, "leading", Number(1.0))?;
        let made = u.construct(u.class("TextField")?, &[])?;
        u.set(made, "embedFonts", u.get(source, "embedFonts")?)?;
        u.set(made, "defaultTextFormat", format)?;
        u.set(made, "selectable", Flag(false))?;
        u.set(made, "mouseEnabled", Flag(false))?;
        u.set(made, "wordWrap", Flag(false))?;
        u.set(
            made,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        Ok(made)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if u.compare(u.get(values, "length")?, Number(8.0), Comparison::Less) {
            u.set(this, "visible", Flag(false))?;
            u.set(this, "_count", Number(0.0))?;
            u.set(this, "_next", Number(0.0))?;
            return Ok(Undefined);
        }
        let code = Number(f64::from(u.int(
            if (u.compare(
                u.at(values, Number(7.0))?,
                Number(1.0),
                Comparison::GreaterEqual,
            )) && (u.compare(
                u.at(values, Number(7.0))?,
                u.path(
                    u.class("survarium.controls.PerfReadout")?,
                    &["LIMITS", "length"],
                )?,
                Comparison::LessEqual,
            )) {
                u.at(values, Number(7.0))?
            } else {
                u.get(u.class("survarium.controls.PerfReadout")?, "NONE")?
            },
        ) as u32));
        u.put(
            u.get(this, "_worst")?,
            u.get(this, "_next")?,
            u.at(values, Number(2.0))?,
        )?;
        u.put(
            u.get(this, "_fps")?,
            u.get(this, "_next")?,
            u.at(values, Number(0.0))?,
        )?;
        u.put(u.get(this, "_limit")?, u.get(this, "_next")?, code)?;
        u.set(
            this,
            "_next",
            Number(
                (u.number(u.plus(u.get(this, "_next")?, Number(1.0))))
                    % (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?)),
            ),
        )?;
        u.set(
            this,
            "_count",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    u.plus(u.get(this, "_count")?, Number(1.0)),
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                ],
            )?,
        )?;
        let lines = u.list(&[
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_hud_perf_frame"),
                    u.at(values, Number(0.0))?,
                    u.send(
                        u.class("survarium.controls.PerfReadout")?,
                        "tenths",
                        &[u.at(values, Number(1.0))?],
                    )?,
                    u.at(values, Number(2.0))?,
                ],
            )?,
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_hud_perf_cpu"),
                    u.at(values, Number(3.0))?,
                    u.at(values, Number(4.0))?,
                ],
            )?,
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_hud_perf_gpu"),
                    u.at(values, Number(5.0))?,
                    u.at(values, Number(6.0))?,
                ],
            )?,
        ]);
        if (u.compare(
            u.get(values, "length")?,
            Number(10.0),
            Comparison::GreaterEqual,
        )) && (u.compare(u.at(values, Number(9.0))?, Number(0.0), Comparison::Greater))
        {
            u.send(
                lines,
                "push",
                &[u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.text("st_srp_hud_perf_memory"),
                        u.send(
                            u.class("survarium.controls.PerfReadout")?,
                            "gigabytes",
                            &[u.at(values, Number(8.0))?],
                        )?,
                        u.send(
                            u.class("survarium.controls.PerfReadout")?,
                            "gigabytes",
                            &[u.at(values, Number(9.0))?],
                        )?,
                    ],
                )?],
            )?;
        }
        let live = u.coerce(
            u.plus(u.send(lines, "join", &[u.text("\x0a")])?, u.text("\x0a")),
            Kind::String,
        );
        let limit = u.coerce(
            u.send(
                u.class("survarium.controls.PerfReadout")?,
                "limitText",
                &[code],
            )?,
            Kind::String,
        );
        let worst = Number(f64::from(u.int(u.send(this, "worstSlot", &[])?)));
        let history = u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.text("st_srp_hud_perf_worst"),
                        u.at(u.get(this, "_fps")?, worst)?,
                        u.at(u.get(this, "_worst")?, worst)?,
                        u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                    ],
                )?,
                u.text("\x0a"),
                u.send(
                    u.class("survarium.controls.PerfReadout")?,
                    "limitText",
                    &[u.at(u.get(this, "_limit")?, worst)?],
                )?,
            ]),
            Kind::String,
        );
        u.set(
            u.get(this, "_field")?,
            "text",
            u.add(&[live, limit, u.text("\x0a"), history]),
        )?;
        u.send(
            this,
            "colour",
            &[
                u.get(live, "length")?,
                u.plus(u.get(live, "length")?, u.get(limit, "length")?),
                u.get(u.class("survarium.controls.PerfReadout")?, "LIMIT")?,
            ],
        )?;
        u.send(
            this,
            "colour",
            &[
                Number(
                    (u.number(u.path(this, &["_field", "text", "length"])?))
                        - (u.number(u.get(history, "length")?)),
                ),
                u.path(this, &["_field", "text", "length"])?,
                u.get(u.class("survarium.controls.PerfReadout")?, "WORST")?,
            ],
        )?;
        u.send(this, "drawGraph", &[])?;
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.5)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            u.path(this, &["_field", "width"])?,
                            u.path(this, &["_graph", "width"])?,
                        ],
                    )?,
                    Number(
                        (2.0)
                            * (u.number(
                                u.get(u.class("survarium.controls.PerfReadout")?, "PADDING")?,
                            )),
                    ),
                ),
                u.add(&[
                    u.path(this, &["_graph", "y"])?,
                    u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?,
                    u.get(u.class("survarium.controls.PerfReadout")?, "PADDING")?,
                ]),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(this, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn worst_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut found = Number(f64::from(u.int(Number(
            ((u.number(u.plus(
                u.get(this, "_next")?,
                u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
            ))) - (1.0))
                % (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?)),
        ))));
        let mut back = Number(f64::from(u.int(Number(1.0))));
        while u.compare(back, u.get(this, "_count")?, Comparison::Less) {
            u.iteration()?;
            slot = Number(f64::from(u.int(Number(
                (((u.number(u.plus(
                    u.get(this, "_next")?,
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                ))) - (1.0))
                    - (u.number(back)))
                    % (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?)),
            ))));
            if u.compare(
                u.at(u.get(this, "_worst")?, slot)?,
                u.at(u.get(this, "_worst")?, found)?,
                Comparison::Greater,
            ) {
                found = Number(f64::from(u.int(slot)));
            }
            back = Number(f64::from(u.int(Number((u.number(back)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(found))))
    }

    fn colour(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from = Number(f64::from(u.int(Value::arg(args, 0))));
        let to = Number(f64::from(u.int(Value::arg(args, 1))));
        let value = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let format = u.send(u.get(this, "_field")?, "getTextFormat", &[from, to])?;
        u.set(format, "color", value)?;
        u.send(u.get(this, "_field")?, "setTextFormat", &[format, from, to])?;
        Ok(Undefined)
    }

    fn draw_graph(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut height: Value;

        let mut y: Value;
        let mut label: Value;
        u.set(
            u.get(this, "_graph")?,
            "x",
            u.get(u.class("survarium.controls.PerfReadout")?, "PADDING")?,
        )?;
        u.set(
            u.get(this, "_graph")?,
            "y",
            u.add(&[
                u.path(this, &["_field", "y"])?,
                u.path(this, &["_field", "height"])?,
                Number(2.0),
            ]),
        )?;
        let g = u.path(this, &["_graph", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.35)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                Number(
                    (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?))
                        * (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?)),
                ),
                u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let mut back = Number(0.0);
        while u.compare(back, u.get(this, "_count")?, Comparison::Less) {
            u.iteration()?;
            slot = Number(f64::from(u.int(Number(
                (((u.number(u.plus(
                    u.get(this, "_next")?,
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                ))) - (1.0))
                    - (u.number(back)))
                    % (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?)),
            ))));
            height = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    u.at(u.get(this, "_worst")?, slot)?,
                    u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?,
                ],
            )?));
            u.send(
                g,
                "beginFill",
                &[u.at(
                    u.get(u.class("survarium.controls.PerfReadout")?, "COLOURS")?,
                    Number((u.number(u.at(u.get(this, "_limit")?, slot)?)) - (1.0)),
                )?],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(
                        (((u.number(
                            u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                        )) - (1.0))
                            - (u.number(back)))
                            * (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?)),
                    ),
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?))
                            - (u.number(height)),
                    ),
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?))
                            - (1.0),
                    ),
                    height,
                ],
            )?;
            u.send(g, "endFill", &[])?;
            if u.compare(
                u.at(u.get(this, "_worst")?, slot)?,
                u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?,
                Comparison::Greater,
            ) {
                u.send(
                    g,
                    "beginFill",
                    &[u.get(u.class("survarium.controls.PerfReadout")?, "TEXT")?],
                )?;
                u.send(
                    g,
                    "drawRect",
                    &[
                        Number(
                            (((u.number(
                                u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                            )) - (1.0))
                                - (u.number(back)))
                                * (u.number(
                                    u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?,
                                )),
                        ),
                        Number(0.0),
                        Number(
                            (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?))
                                - (1.0),
                        ),
                        Number(2.0),
                    ],
                )?;
                u.send(g, "endFill", &[])?;
            }
            back = Number(f64::from(u.int(Number((u.number(back)) + 1.0))));
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.controls.PerfReadout")?,
                &["LINES_MS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            y = Number(
                (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SCALE_MS")?))
                    - (u.number(u.at(
                        u.get(u.class("survarium.controls.PerfReadout")?, "LINES_MS")?,
                        i,
                    )?)),
            );
            u.send(
                g,
                "beginFill",
                &[
                    u.get(u.class("survarium.controls.PerfReadout")?, "TEXT")?,
                    Number(0.45),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    y,
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?))
                            * (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?)),
                    ),
                    Number(1.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            label = u.at(u.get(this, "_labels")?, i)?;
            u.set(
                label,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.text("st_srp_hud_perf_ms"),
                        u.send(
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number(
                                        (u.number(u.at(
                                            u.get(
                                                u.class("survarium.controls.PerfReadout")?,
                                                "LINES_MS",
                                            )?,
                                            i,
                                        )?)) * (10.0),
                                    )],
                                )?)) / (10.0),
                            ),
                            "toString",
                            &[],
                        )?,
                    ],
                )?,
            )?;
            u.set(
                label,
                "x",
                u.plus(
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?))
                            * (u.number(u.get(u.class("survarium.controls.PerfReadout")?, "BAR")?)),
                    ),
                    Number(3.0),
                ),
            )?;
            u.set(
                label,
                "y",
                Number((u.number(y)) - ((u.number(u.get(label, "height")?)) / (2.0))),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn limit_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let code = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.at(
                    u.get(this, "LIMITS")?,
                    Number(
                        (u.number(
                            if (u.compare(code, Number(1.0), Comparison::GreaterEqual))
                                && (u.compare(
                                    code,
                                    u.path(this, &["LIMITS", "length"])?,
                                    Comparison::LessEqual,
                                ))
                            {
                                code
                            } else {
                                u.get(this, "NONE")?
                            },
                        )) - (1.0),
                    ),
                )?],
            )?,
            Kind::String,
        ))
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.path(this, &["_field", "text"])?, Kind::String))
    }

    fn tenths(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(u.coerce(
            u.send(
                Number((u.number(value)) / (10.0)),
                "toFixed",
                &[Number(1.0)],
            )?,
            Kind::String,
        ))
    }

    fn gigabytes(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mib = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(u.coerce(
            u.send(
                Number((u.number(mib)) / (1024.0)),
                "toFixed",
                &[Number(1.0)],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TEXT_SIZE", Number(15.0))?;
        u.set(this, "LABEL_SIZE", Number(12.0))?;
        u.set(this, "PADDING", Number(6.0))?;
        u.set(this, "TEXT", Number(16777215.0))?;
        u.set(this, "LIMIT", Number(16765517.0))?;
        u.set(this, "WORST", Number(16756848.0))?;
        u.set(
            this,
            "LIMITS",
            u.list(&[
                u.text("st_srp_hud_perf_limit_cap"),
                u.text("st_srp_hud_perf_limit_memory"),
                u.text("st_srp_hud_perf_limit_gpu"),
                u.text("st_srp_hud_perf_limit_gpu_vsync"),
                u.text("st_srp_hud_perf_limit_game"),
                u.text("st_srp_hud_perf_limit_render"),
                u.text("st_srp_hud_perf_limit_none"),
                u.text("st_srp_hud_perf_limit_vsync"),
                u.text("st_srp_hud_perf_limit_outside"),
            ]),
        )?;
        u.set(this, "NONE", Number(7.0))?;
        u.set(this, "GPU", Number(5941759.0))?;
        u.set(this, "CPU", Number(16742981.0))?;
        u.set(this, "NEITHER", Number(10132122.0))?;
        u.set(
            this,
            "COLOURS",
            u.list(&[
                u.get(this, "NEITHER")?,
                u.get(this, "GPU")?,
                u.get(this, "GPU")?,
                u.get(this, "GPU")?,
                u.get(this, "CPU")?,
                u.get(this, "CPU")?,
                u.get(this, "NEITHER")?,
                u.get(this, "NEITHER")?,
                u.get(this, "NEITHER")?,
            ]),
        )?;
        u.set(this, "SECONDS", Number(60.0))?;
        u.set(this, "BAR", Number(4.0))?;
        u.set(this, "SCALE_MS", Number(50.0))?;
        u.set(
            this,
            "LINES_MS",
            u.list(&[Number((1000.0) / (60.0)), Number((1000.0) / (30.0))]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut label: Value;
        u.set(
            this,
            "_worst",
            u.construct(
                u.class("Vector")?,
                &[
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                    Flag(true),
                ],
            )?,
        )?;
        u.set(
            this,
            "_fps",
            u.construct(
                u.class("Vector")?,
                &[
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                    Flag(true),
                ],
            )?,
        )?;
        u.set(
            this,
            "_limit",
            u.construct(
                u.class("Vector")?,
                &[
                    u.get(u.class("survarium.controls.PerfReadout")?, "SECONDS")?,
                    Flag(true),
                ],
            )?,
        )?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "visible", Flag(false))?;
        u.set(
            this,
            "_field",
            u.send(
                u.class("survarium.controls.PerfReadout")?,
                "field",
                &[u.get(u.class("survarium.controls.PerfReadout")?, "TEXT_SIZE")?],
            )?,
        )?;
        u.set(u.get(this, "_field")?, "multiline", Flag(true))?;
        u.set(
            u.get(this, "_field")?,
            "x",
            u.set(
                u.get(this, "_field")?,
                "y",
                u.get(u.class("survarium.controls.PerfReadout")?, "PADDING")?,
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_field")?])?;
        u.set(this, "_graph", u.construct(u.class("Sprite")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "_graph")?])?;
        u.set(this, "_labels", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.controls.PerfReadout")?,
                &["LINES_MS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            label = u.send(
                u.class("survarium.controls.PerfReadout")?,
                "field",
                &[u.get(u.class("survarium.controls.PerfReadout")?, "LABEL_SIZE")?],
            )?;
            u.set(label, "alpha", Number(0.7))?;
            u.send(u.get(this, "_labels")?, "push", &[label])?;
            u.send(u.get(this, "_graph")?, "addChild", &[label])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }
}

pub mod player_list {
    use super::*;
    pub const PLAYER_LIST: Panel = Panel {
        name: "survarium.controls.PlayerList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("COLUMN_ROWS", Kind::Int),
            Method("byStanding", by_standing),
            Method("clanOf", clan_of),
            Method("byClanAndName", by_clan_and_name),
            Method("groupOf", group_of),
            Method("heldOf", held_of),
            Method("ladderOf", ladder_of),
            Method("compare", compare),
        ],
        instance: &[
            Field("_players", Kind::Reference),
            Field("_team1", Kind::Reference),
            Field("_team2", Kind::Reference),
            Field("_team1DP", Kind::Reference),
            Field("_team2DP", Kind::Reference),
            Field("_playerName", Kind::String),
            Field("_autoSizeLists", Kind::Boolean),
            Field("_namesOnly", Kind::Boolean),
            Field("_ranked", Kind::Boolean),
            Field("_held", Kind::Reference),
            Field("_ladder", Kind::Reference),
            Field("_frozen", Kind::Reference),
            Field("_factionHeaders", Kind::Reference),
            Field("team1", Kind::Reference),
            Field("team2", Kind::Reference),
            Field("team1list", Kind::Reference),
            Field("team2list", Kind::Reference),
            Write("autoSizeLists", set_auto_size_lists),
            Read("autoSizeLists", get_auto_size_lists),
            Read("namesOnly", get_names_only),
            Write("namesOnly", set_names_only),
            Method("isFrozen", is_frozen),
            Write("frozen", set_frozen),
            Method("redrawRows", redraw_rows),
            Read("ranked", get_ranked),
            Write("ranked", set_ranked),
            Read("ladder", get_ladder),
            Write("ladder", set_ladder),
            Read("held", get_held),
            Write("held", set_held),
            Method("giveHeld", give_held),
            Method("columnOf", column_of),
            Method("showHeaders", show_headers),
            Method("headColumns", head_columns),
            Method("head", head),
            Method("showTeamNames", show_team_names),
            Method("onListIndexChange", on_list_index_change),
            Method("set_local_name", set_local_name),
            Method("addPlayersList", add_players_list),
            Method("set_online_player", set_online_player),
            Method("updatePlayer", update_player),
            Method("sortTeam", sort_team),
            Method("splitTeams", split_teams),
            Method("populateTeams", populate_teams),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_auto_size_lists(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_autoSizeLists", value)?;
        if u.truth(u.get(this, "_autoSizeLists")?) {
            u.set(
                u.get(this, "team1list")?,
                "height",
                Number(
                    (u.number(u.path(this, &["team1list", "rowHeight"])?))
                        * (u.number(if u.truth(u.path(this, &["team1list", "dataProvider"])?) {
                            u.path(this, &["team1list", "dataProvider", "length"])?
                        } else {
                            Number(0.0)
                        })),
                ),
            )?;
            u.set(
                u.get(this, "team2list")?,
                "height",
                Number(
                    (u.number(u.path(this, &["team2list", "rowHeight"])?))
                        * (u.number(if u.truth(u.path(this, &["team2list", "dataProvider"])?) {
                            u.path(this, &["team2list", "dataProvider", "length"])?
                        } else {
                            Number(0.0)
                        })),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn get_auto_size_lists(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_autoSizeLists")?)))
    }

    fn get_names_only(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_namesOnly")?)))
    }

    fn set_names_only(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_namesOnly")?) {
            return Ok(Undefined);
        }
        u.set(this, "_namesOnly", value)?;
        u.send(this, "showHeaders", &[Flag(!(u.truth(value)))])?;
        if u.truth(u.get(this, "_players")?) {
            u.send(this, "splitTeams", &[])?;
            u.send(this, "populateTeams", &[])?;
        }
        Ok(Undefined)
    }

    fn is_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth(u.send(
            u.get(this, "_frozen")?,
            "has",
            &[place],
        )?)))
    }

    fn set_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = Value::arg(args, 0);
        if u.equals(places, u.get(this, "_frozen")?) {
            return Ok(Undefined);
        }
        u.set(this, "_frozen", places)?;
        u.send(this, "redrawRows", &[])?;
        Ok(Undefined)
    }

    fn redraw_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut column: Value;
        {
            let iteration_values = u.list(&[u.get(this, "_team1DP")?, u.get(this, "_team2DP")?]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                column = u.at(iteration_values, key_of)?;
                if u.truth(column) {
                    u.send(column, "invalidate", &[])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn get_ranked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_ranked")?)))
    }

    fn set_ranked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_ranked", value)?;
        u.send(this, "showTeamNames", &[])?;
        if u.truth(u.get(this, "_players")?) {
            u.send(this, "splitTeams", &[])?;
            u.send(this, "populateTeams", &[])?;
        }
        Ok(Undefined)
    }

    fn get_ladder(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_ladder")
    }

    fn set_ladder(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kills = Value::arg(args, 0);
        u.set(this, "_ladder", kills)?;
        if u.truth(u.get(this, "_players")?) {
            u.send(this, "giveHeld", &[u.get(this, "_players")?])?;
            u.send(this, "splitTeams", &[])?;
            u.send(this, "populateTeams", &[])?;
        }
        Ok(Undefined)
    }

    fn get_held(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_held")
    }

    fn set_held(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let seconds = Value::arg(args, 0);
        u.set(this, "_held", seconds)?;
        if u.truth(u.get(this, "_players")?) {
            u.send(this, "giveHeld", &[u.get(this, "_players")?])?;
            u.send(this, "splitTeams", &[])?;
            u.send(this, "populateTeams", &[])?;
        }
        Ok(Undefined)
    }

    fn give_held(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        let mut row: Value;
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.set(
                    row,
                    "held",
                    if (!u.get(this, "_held")?.missing())
                        && (u.compare(
                            Number(f64::from(u.int(u.get(row, "id")?))),
                            u.path(this, &["_held", "length"])?,
                            Comparison::Less,
                        ))
                    {
                        u.at(
                            u.get(this, "_held")?,
                            Number(f64::from(u.int(u.get(row, "id")?))),
                        )?
                    } else {
                        Undefined
                    },
                )?;
                u.set(
                    row,
                    "ladder",
                    if (!u.get(this, "_ladder")?.missing())
                        && (u.compare(
                            Number(f64::from(u.int(u.get(row, "id")?))),
                            u.path(this, &["_ladder", "length"])?,
                            Comparison::Less,
                        ))
                    {
                        u.at(
                            u.get(this, "_ladder")?,
                            Number(f64::from(u.int(u.get(row, "id")?))),
                        )?
                    } else {
                        Undefined
                    },
                )?;
            }
        }
        Ok(Undefined)
    }

    fn by_standing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let a = Value::arg(args, 0);
        let b = Value::arg(args, 1);

        let mut order = Number(f64::from(u.int(u.send(
            this,
            "compare",
            &[u.send(this, "heldOf", &[b])?, u.send(this, "heldOf", &[a])?],
        )?)));
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    u.send(this, "ladderOf", &[b])?,
                    u.send(this, "ladderOf", &[a])?,
                ],
            )?)));
        }
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(b, "kills")?)),
                    Number(u.number(u.get(a, "kills")?)),
                ],
            )?)));
        }
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(b, "score")?)),
                    Number(u.number(u.get(a, "score")?)),
                ],
            )?)));
        }
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(b, "rank")?)),
                    Number(u.number(u.get(a, "rank")?)),
                ],
            )?)));
        }
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(a, "deaths")?)),
                    Number(u.number(u.get(b, "deaths")?)),
                ],
            )?)));
        }
        Ok(Number(f64::from(u.int(if !u.equals(order, Number(0.0)) {
            order
        } else {
            u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(a, "id")?)),
                    Number(u.number(u.get(b, "id")?)),
                ],
            )?
        }))))
    }

    fn column_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = u.coerce(Value::arg(args, 0), Kind::String);
        let value = Value::arg(args, 1);
        let mut column: Value;
        let mut i: Value;
        {
            let iteration_values = u.list(&[u.get(this, "_team1DP")?, u.get(this, "_team2DP")?]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                column = u.at(iteration_values, key_of)?;
                if u.truth(column) {
                    i = Number(0.0);
                    while u.compare(i, u.get(column, "length")?, Comparison::Less) {
                        u.iteration()?;
                        if u.equals(u.at(u.at(column, i)?, field)?, value) {
                            return Ok(column);
                        }
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                    }
                }
            }
        }
        Ok(Null)
    }

    fn clan_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let end = Number(f64::from(u.int(u.send(
            name,
            "indexOf",
            &[u.text("] ")],
        )?)));
        Ok(u.coerce(
            if (u.equals(u.send(name, "charAt", &[Number(0.0)])?, u.text("[")))
                && (u.compare(end, Number(1.0), Comparison::Greater))
            {
                u.send(name, "substring", &[Number(1.0), end])?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn by_clan_and_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let a = Value::arg(args, 0);
        let b = Value::arg(args, 1);

        let mut order = Number(f64::from(u.int(u.send(
            this,
            "compare",
            &[
                u.send(this, "groupOf", &[u.get(a, "name")?])?,
                u.send(this, "groupOf", &[u.get(b, "name")?])?,
            ],
        )?)));
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    u.send(
                        u.send(this, "clanOf", &[u.get(a, "name")?])?,
                        "toLowerCase",
                        &[],
                    )?,
                    u.send(
                        u.send(this, "clanOf", &[u.get(b, "name")?])?,
                        "toLowerCase",
                        &[],
                    )?,
                ],
            )?)));
        }
        if u.equals(order, Number(0.0)) {
            order = Number(f64::from(u.int(u.send(
                this,
                "compare",
                &[
                    u.send(u.string(u.get(a, "name")?), "toLowerCase", &[])?,
                    u.send(u.string(u.get(b, "name")?), "toLowerCase", &[])?,
                ],
            )?)));
        }
        Ok(Number(f64::from(u.int(if !u.equals(order, Number(0.0)) {
            order
        } else {
            u.send(
                this,
                "compare",
                &[
                    Number(u.number(u.get(a, "id")?)),
                    Number(u.number(u.get(b, "id")?)),
                ],
            )?
        }))))
    }

    fn group_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let clan = u.coerce(u.send(this, "clanOf", &[name])?, Kind::String);
        Ok(Number(f64::from(u.int(if u.equals(clan, u.text("")) {
            Number(1.0)
        } else {
            if u.equals(u.send(clan, "toUpperCase", &[])?, u.text("BOT")) {
                Number(2.0)
            } else {
                Number(0.0)
            }
        }))))
    }

    fn held_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        Ok(Number(u.number(if u.get(row, "held")?.missing() {
            Number(0.0)
        } else {
            Number(u.number(u.get(row, "held")?))
        })))
    }

    fn ladder_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        Ok(Number(u.number(if u.get(row, "ladder")?.missing() {
            Number(0.0)
        } else {
            Number(u.number(u.get(row, "ladder")?))
        })))
    }

    fn compare(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let a = Value::arg(args, 0);
        let b = Value::arg(args, 1);
        Ok(Number(f64::from(u.int(
            if u.compare(a, b, Comparison::Less) {
                Number(-1.0)
            } else {
                if u.compare(a, b, Comparison::Greater) {
                    Number(1.0)
                } else {
                    Number(0.0)
                }
            },
        ))))
    }

    fn show_headers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));

        let mut child: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(this, "getChildAt", &[i])?;
            if ((((!u.equals(child, u.get(this, "team1")?))
                && (!u.equals(child, u.get(this, "team2")?)))
                && (!u.equals(child, u.get(this, "team1list")?)))
                && (!u.equals(child, u.get(this, "team2list")?)))
                && (u.equals(
                    u.send(u.get(this, "_factionHeaders")?, "indexOf", &[child])?,
                    Number(-1.0),
                ))
            {
                u.set(child, "visible", shown)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn head_columns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ally = Value::arg(args, 0);
        let enemy = Value::arg(args, 1);
        u.set(this, "_factionHeaders", u.list(&[ally, enemy]))?;
        u.send(
            this,
            "head",
            &[ally, u.get(this, "team1list")?, u.get(this, "team1")?],
        )?;
        u.send(
            this,
            "head",
            &[enemy, u.get(this, "team2list")?, u.get(this, "team2")?],
        )?;
        u.send(this, "showTeamNames", &[])?;
        Ok(Undefined)
    }

    fn head(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let header = Value::arg(args, 0);
        let column = Value::arg(args, 1);
        let title = Value::arg(args, 2);
        if !u.equals(u.get(header, "parent")?, this) {
            u.send(this, "addChild", &[header])?;
        }
        u.send(header, "fit", &[u.get(column, "width")?])?;
        u.set(header, "x", u.get(column, "x")?)?;
        u.set(
            header,
            "y",
            if !title.missing() {
                u.plus(
                    u.get(title, "y")?,
                    Number(
                        ((u.number(u.get(title, "height")?))
                            - (u.number(u.get(header, "height")?)))
                            / (2.0),
                    ),
                )
            } else {
                Number((u.number(u.get(column, "y")?)) - (u.number(u.get(header, "height")?)))
            },
        )?;
        Ok(Undefined)
    }

    fn show_team_names(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut headed: Value;
        let mut header: Value;
        if (u.truth(u.get(this, "team1")?)) && (u.truth(u.get(this, "team2")?)) {
            headed = Flag(false);
            {
                let iteration_values = u.get(this, "_factionHeaders")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    header = u.at(iteration_values, key_of)?;
                    headed = Flag(u.truth({
                        let test = headed;
                        if u.truth(test) {
                            test
                        } else {
                            u.get(header, "visible")?
                        }
                    }));
                }
            }
            u.set(
                u.get(this, "team1")?,
                "visible",
                u.set(u.get(this, "team2")?, "visible", {
                    let test = Flag(!(u.truth(u.get(this, "_ranked")?)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(headed)))
                    }
                })?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_list_index_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(
            u.get(
                u.cast(
                    u.get(e, "target")?,
                    u.class("scaleform.clik.controls.ScrollingList")?,
                ),
                "selectedIndex",
            )?,
            Number(-1.0),
        ) {
            return Ok(Undefined);
        }
        if u.equals(u.get(e, "target")?, u.get(this, "team1list")?) {
            u.set(u.get(this, "team2list")?, "selectedIndex", Number(-1.0))?;
        } else {
            u.set(u.get(this, "team1list")?, "selectedIndex", Number(-1.0))?;
        }
        u.send(u.get(this, "team2list")?, "validateNow", &[])?;
        u.send(u.get(this, "team2list")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn set_local_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut t: Value;
        u.set(this, "_playerName", value)?;
        let mut player_squad = Number(f64::from(u.int(Number(-1.0))));
        if u.truth(u.get(this, "_players")?) {
            t = Number(0.0);
            while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_players")?, t)?, "name")?,
                    u.get(this, "_playerName")?,
                ) {
                    u.set(u.at(u.get(this, "_players")?, t)?, "isLocal", Flag(true))?;
                    player_squad = Number(f64::from(
                        u.int(u.get(u.at(u.get(this, "_players")?, t)?, "squad_id")?),
                    ));
                }
                t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
            }
            t = Number(0.0);
            while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_players")?, t)?, "squad_id")?,
                    player_squad,
                ) {
                    u.set(
                        u.at(u.get(this, "_players")?, t)?,
                        "isLocalSquad",
                        Flag(true),
                    )?;
                }
                t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
            }
            u.send(this, "splitTeams", &[])?;
            u.send(this, "populateTeams", &[])?;
        }
        Ok(Undefined)
    }

    fn add_players_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        u.set(this, "_players", players)?;
        u.send(this, "giveHeld", &[u.get(this, "_players")?])?;
        let mut player_squad = Number(f64::from(u.int(Number(-1.0))));
        let mut t = Number(0.0);
        while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.get(u.at(u.get(this, "_players")?, t)?, "score")?
                .missing()
            {
                u.set(u.at(u.get(this, "_players")?, t)?, "score", Number(0.0))?;
            }
            if u.equals(
                u.get(u.at(u.get(this, "_players")?, t)?, "name")?,
                u.get(this, "_playerName")?,
            ) {
                u.set(u.at(u.get(this, "_players")?, t)?, "isLocal", Flag(true))?;
                player_squad = Number(f64::from(
                    u.int(u.get(u.at(u.get(this, "_players")?, t)?, "squad_id")?),
                ));
            }
            t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
        }
        t = Number(0.0);
        while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_players")?, t)?, "squad_id")?,
                player_squad,
            ) {
                u.set(
                    u.at(u.get(this, "_players")?, t)?,
                    "isLocalSquad",
                    Flag(true),
                )?;
            }
            t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
        }
        u.send(this, "splitTeams", &[])?;
        u.send(this, "populateTeams", &[])?;
        Ok(Undefined)
    }

    fn set_online_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let bool = Flag(u.truth(Value::arg(args, 1)));

        let mut t = Number(0.0);
        while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(u.get(this, "_players")?, t)?, "name")?, name) {
                if u.equals(u.get(u.at(u.get(this, "_players")?, t)?, "online")?, bool) {
                    return Ok(Undefined);
                }
                break;
            }
            t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
        }
        let team_dp = u.send(this, "columnOf", &[u.text("name"), name])?;
        if team_dp.missing() {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(team_dp, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(team_dp, i)?, "name")?, name) {
                u.set(u.at(team_dp, i)?, "online", bool)?;
                u.send(team_dp, "invalidate", &[])?;
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player = Value::arg(args, 0);

        let origin: Value;
        let mut j: Value;
        let mut t = Number(0.0);
        while u.compare(t, u.path(this, &["_players", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_players")?, t)?, "id")?,
                u.get(player, "id")?,
            ) {
                origin = u.at(u.get(this, "_players")?, t)?;
                if ((((u.equals(u.get(player, "kills")?, u.get(origin, "kills")?))
                    && (u.equals(u.get(player, "deaths")?, u.get(origin, "deaths")?)))
                    && (u.equals(u.get(player, "ping")?, u.get(origin, "ping")?)))
                    && (u.equals(u.get(player, "artifacts")?, u.get(origin, "artifacts")?)))
                    && (u.equals(u.get(player, "rank")?, u.get(origin, "rank")?))
                {
                    return Ok(Undefined);
                }
                break;
            }
            t = Number(f64::from(u.int(Number((u.number(t)) + 1.0)) as u32));
        }
        let team_dp = u.send(this, "columnOf", &[u.text("id"), u.get(player, "id")?])?;
        if team_dp.missing() {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(team_dp, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(team_dp, i)?, "id")?, u.get(player, "id")?) {
                if u.get(player, "score")?.missing() {
                    u.set(player, "score", Number(0.0))?;
                }
                u.set(u.at(team_dp, i)?, "kills", u.get(player, "kills")?)?;
                u.set(u.at(team_dp, i)?, "deaths", u.get(player, "deaths")?)?;
                u.set(u.at(team_dp, i)?, "ping", u.get(player, "ping")?)?;
                u.set(u.at(team_dp, i)?, "artifacts", u.get(player, "artifacts")?)?;
                u.set(u.at(team_dp, i)?, "rank", u.get(player, "rank")?)?;
                u.set(u.at(team_dp, i)?, "score", u.get(player, "score")?)?;
                if u.truth(u.get(this, "_ranked")?) {
                    u.send(this, "splitTeams", &[])?;
                    u.send(this, "populateTeams", &[])?;
                    return Ok(Undefined);
                }
                u.send(this, "sortTeam", &[team_dp])?;
                j = Number(0.0);
                while u.compare(j, u.get(team_dp, "length")?, Comparison::Less) {
                    u.iteration()?;

                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
                u.send(team_dp, "invalidate", &[])?;
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn sort_team(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Value::arg(args, 0);

        let mut i = Number(0.0);
        while u.compare(i, u.get(team, "length")?, Comparison::Less) {
            u.iteration()?;

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.truth(u.get(this, "_namesOnly")?) {
            u.send(
                team,
                "sort",
                &[u.get(u.class("survarium.controls.PlayerList")?, "byClanAndName")?],
            )?;
        } else if u.truth(u.get(this, "_ranked")?) {
            u.send(
                team,
                "sort",
                &[u.get(u.class("survarium.controls.PlayerList")?, "byStanding")?],
            )?;
        } else {
            u.send(
                team,
                "sortOn",
                &[
                    u.list(&[
                        u.text("score"),
                        u.text("rank"),
                        u.text("kills"),
                        u.text("deaths"),
                    ]),
                    Number(f64::from(
                        u.int(u.get(u.class("Array")?, "NUMERIC")?)
                            | u.int(u.get(u.class("Array")?, "DESCENDING")?),
                    )),
                ],
            )?;
        }
        i = Number(0.0);
        while u.compare(i, u.get(team, "length")?, Comparison::Less) {
            u.iteration()?;

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn split_teams(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ranking: Value;
        u.set(this, "_team1", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_team2", u.construct(u.class("Array")?, &[])?)?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_players", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.get(u.at(u.get(this, "_players")?, i)?, "kills")?
                .missing()
            {
                u.set(u.at(u.get(this, "_players")?, i)?, "kills", Number(0.0))?;
            }
            if u.get(u.at(u.get(this, "_players")?, i)?, "deaths")?
                .missing()
            {
                u.set(u.at(u.get(this, "_players")?, i)?, "deaths", Number(0.0))?;
            }
            if u.get(u.at(u.get(this, "_players")?, i)?, "score")?
                .missing()
            {
                u.set(u.at(u.get(this, "_players")?, i)?, "score", Number(0.0))?;
            }
            if !(u.truth(u.get(this, "_ranked")?)) {
                u.send(
                    if u.equals(
                        u.get(u.at(u.get(this, "_players")?, i)?, "team")?,
                        Number(1.0),
                    ) {
                        u.get(this, "_team1")?
                    } else {
                        u.get(this, "_team2")?
                    },
                    "push",
                    &[u.at(u.get(this, "_players")?, i)?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.truth(u.get(this, "_ranked")?) {
            ranking = u.send(u.get(this, "_players")?, "concat", &[])?;
            u.send(
                ranking,
                "sort",
                &[if u.truth(u.get(this, "_namesOnly")?) {
                    u.get(u.class("survarium.controls.PlayerList")?, "byClanAndName")?
                } else {
                    u.get(u.class("survarium.controls.PlayerList")?, "byStanding")?
                }],
            )?;
            u.set(
                this,
                "_team1",
                u.send(
                    ranking,
                    "slice",
                    &[
                        Number(0.0),
                        u.get(u.class("survarium.controls.PlayerList")?, "COLUMN_ROWS")?,
                    ],
                )?,
            )?;
            u.set(
                this,
                "_team2",
                u.send(
                    ranking,
                    "slice",
                    &[u.get(u.class("survarium.controls.PlayerList")?, "COLUMN_ROWS")?],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn populate_teams(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut l: Value;

        u.set(
            this,
            "_team1DP",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_team1")?],
            )?,
        )?;
        u.send(this, "sortTeam", &[u.get(this, "_team1DP")?])?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_team1DP", "length"])?, Comparison::Less) {
            u.iteration()?;

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(
            u.get(this, "team1list")?,
            "dataProvider",
            u.get(this, "_team1DP")?,
        )?;
        u.set(
            this,
            "_team2DP",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_team2")?],
            )?,
        )?;
        u.send(this, "sortTeam", &[u.get(this, "_team2DP")?])?;
        u.set(
            u.get(this, "team2list")?,
            "dataProvider",
            u.get(this, "_team2DP")?,
        )?;
        if u.truth(u.get(this, "_autoSizeLists")?) {
            u.set(
                u.get(this, "team1list")?,
                "height",
                Number(
                    (u.number(u.path(this, &["team1list", "rowHeight"])?))
                        * (u.number(u.path(this, &["_team1DP", "length"])?)),
                ),
            )?;
            u.set(
                u.get(this, "team2list")?,
                "height",
                Number(
                    (u.number(u.path(this, &["team2list", "rowHeight"])?))
                        * (u.number(u.path(this, &["_team2DP", "length"])?)),
                ),
            )?;
        }

        if u.truth(u.get(this, "_team1")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_team1DP", "length"])?) as u32
            ));
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_team1DP")?, i)?, "name")?,
                    u.get(this, "_playerName")?,
                ) {
                    u.set(u.get(this, "team1list")?, "selectedIndex", i)?;
                    u.send(u.get(this, "team1list")?, "validateNow", &[])?;
                    return Ok(Undefined);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        if u.truth(u.get(this, "_team2DP")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_team2DP", "length"])?) as u32
            ));
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_team2DP")?, i)?, "name")?,
                    u.get(this, "_playerName")?,
                ) {
                    u.set(u.get(this, "team2list")?, "selectedIndex", i)?;
                    u.send(u.get(this, "team2list")?, "validateNow", &[])?;
                    return Ok(Undefined);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COLUMN_ROWS", Number(10.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_playerName", u.text(""))?;
        u.set(
            this,
            "_frozen",
            u.get(u.class("survarium.modes.FrozenPlaces")?, "NONE")?,
        )?;
        u.set(this, "_factionHeaders", u.list(&[]))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            u.get(this, "team1list")?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onListIndexChange")?],
        )?;
        u.send(
            u.get(this, "team2list")?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onListIndexChange")?],
        )?;
        if (u.truth(u.get(this, "team1")?)) && (u.truth(u.get(this, "team2")?)) {
            u.set(
                u.get(this, "team1")?,
                "mouseEnabled",
                u.set(u.get(this, "team2")?, "mouseEnabled", Flag(false))?,
            )?;
        }
        Ok(Undefined)
    }
}

pub mod player_list_renderer {
    use super::*;
    pub const PLAYER_LIST_RENDERER: Panel = Panel {
        name: "survarium.controls.PlayerListRenderer",
        base: "scaleform.clik.controls.Button",
        interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
        shared: &[],
        instance: &[
            Field("_index", Kind::Uint),
            Field("_selectable", Kind::Boolean),
            Field("ui_name", Kind::Reference),
            Field("ui_ping", Kind::Reference),
            Field("ui_kills", Kind::Reference),
            Field("ui_deaths", Kind::Reference),
            Field("ui_rank", Kind::Reference),
            Field("ui_score", Kind::Reference),
            Field("ui_artifacts", Kind::Reference),
            Field("background", Kind::Reference),
            Field("squad_icon", Kind::Reference),
            Field("ui_sqad", Kind::Reference),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("index", get_index),
            Write("index", set_index),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Method("setListData", set_list_data),
            Method("setData", set_data),
            Method("updateData", update_data),
            Read("namesOnly", get_names_only),
            Read("board", get_board),
            Field("_nameWidth", Kind::Number),
            Method("showStats", show_stats),
            Method("columnsRight", columns_right),
            Method("toString", to_string),
            Method("draw", draw),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_index")?) as u32)))
    }

    fn set_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_index", value)?;
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selectable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", {
            let test = value;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        })?;
        Ok(Undefined)
    }

    fn set_list_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list_data = Value::arg(args, 0);
        u.set(this, "index", u.get(list_data, "index")?)?;
        u.set(this, "selected", u.get(list_data, "selected")?)?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "_data", data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut color_transform: Value;
        let clr: Value;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "ui_name")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            if (!u.path(this, &["_data", "online"])?.missing())
                && (u.equals(u.path(this, &["_data", "online"])?, Flag(false)))
            {
                u.set(u.get(this, "ui_name")?, "textColor", Number(10066329.0))?;
            } else {
                clr = Number(f64::from(u.int(
                    if u.truth(u.path(this, &["_data", "isLocal"])?) {
                        u.get(u.class("survarium.constants.Colors")?, "PLAYER")?
                    } else {
                        Number(16777215.0)
                    },
                )));
                u.set(u.get(this, "ui_name")?, "textColor", clr)?;
            }
            u.set(
                u.get(this, "ui_kills")?,
                "text",
                u.path(this, &["_data", "kills"])?,
            )?;
            u.set(
                u.get(this, "ui_deaths")?,
                "text",
                u.path(this, &["_data", "deaths"])?,
            )?;
            u.set(
                u.get(this, "ui_rank")?,
                "text",
                if !u.path(this, &["_data", "held"])?.missing() {
                    u.send(
                        u.class("survarium.modes.CatchBatteryState")?,
                        "clock",
                        &[Number(f64::from(u.int(u.path(this, &["_data", "held"])?)))],
                    )?
                } else {
                    if !u.path(this, &["_data", "ladder"])?.missing() {
                        u.string(Number(f64::from(
                            u.int(u.path(this, &["_data", "ladder"])?),
                        )))
                    } else {
                        u.path(this, &["_data", "rank"])?
                    }
                },
            )?;
            if u.truth(u.get(this, "ui_score")?) {
                u.set(
                    u.get(this, "ui_score")?,
                    "text",
                    u.path(this, &["_data", "score"])?,
                )?;
            }
            u.send(
                this,
                "showStats",
                &[Flag(!(u.truth(u.get(this, "namesOnly")?)))],
            )?;
            if u.truth(u.get(this, "background")?) {
                if u.equals(u.path(this, &["_data", "isLocal"])?, Flag(true)) {
                    color_transform = u.construct(u.class("ColorTransform")?, &[])?;
                    u.set(color_transform, "color", Number(16777215.0))?;
                    u.set(
                        u.path(this, &["background", "transform"])?,
                        "colorTransform",
                        color_transform,
                    )?;
                    u.set(u.get(this, "background")?, "visible", Flag(true))?;
                    u.set(u.get(this, "background")?, "alpha", Number(0.15))?;
                } else {
                    u.set(
                        u.get(this, "background")?,
                        "visible",
                        Flag(u.equals(
                            Number((u.number(u.get(this, "index")?)) % (2.0)),
                            Number(0.0),
                        )),
                    )?;
                    u.set(
                        u.path(this, &["background", "transform"])?,
                        "colorTransform",
                        u.construct(u.class("ColorTransform")?, &[])?,
                    )?;
                    u.set(u.get(this, "background")?, "alpha", Number(0.25))?;
                }
            }
            if u.truth(u.get(this, "squad_icon")?) {
                if (u.equals(u.path(this, &["_data", "squad_state"])?, Number(1.0)))
                    || (u.equals(u.path(this, &["_data", "squad_state"])?, Number(2.0)))
                {
                    u.set(u.get(this, "squad_icon")?, "visible", Flag(true))?;
                    u.send(
                        u.get(this, "squad_icon")?,
                        "gotoAndStop",
                        &[u.path(this, &["_data", "squad_id"])?],
                    )?;
                    if !u.equals(u.path(this, &["_data", "team"])?, Number(1.0)) {
                        u.set(u.get(this, "ui_name")?, "textColor", Number(16777215.0))?;
                        color_transform = u.construct(u.class("ColorTransform")?, &[])?;
                        u.set(color_transform, "color", Number(16711680.0))?;
                        u.set(
                            u.path(this, &["squad_icon", "transform"])?,
                            "colorTransform",
                            color_transform,
                        )?;
                    } else {
                        if u.truth(u.path(this, &["_data", "isLocal"])?) {
                            u.set(
                                u.get(this, "ui_name")?,
                                "textColor",
                                u.get(u.class("survarium.constants.Colors")?, "PLAYER")?,
                            )?;
                        } else {
                            u.set(
                                u.get(this, "ui_name")?,
                                "textColor",
                                if u.truth(u.path(this, &["_data", "isLocalSquad"])?) {
                                    Number(11790999.0)
                                } else {
                                    Number(16777215.0)
                                },
                            )?;
                        }
                        color_transform = u.construct(u.class("ColorTransform")?, &[])?;
                        u.set(
                            color_transform,
                            "color",
                            if u.truth(u.path(this, &["_data", "isLocalSquad"])?) {
                                Number(11790999.0)
                            } else {
                                Number(10321495.0)
                            },
                        )?;
                        u.set(
                            u.path(this, &["squad_icon", "transform"])?,
                            "colorTransform",
                            color_transform,
                        )?;
                    }
                    if (!u.path(this, &["_data", "online"])?.missing())
                        && (u.equals(u.path(this, &["_data", "online"])?, Flag(false)))
                    {
                        u.set(u.get(this, "ui_name")?, "textColor", Number(10066329.0))?;
                    }
                } else {
                    u.set(u.get(this, "squad_icon")?, "visible", Flag(false))?;
                    u.send(u.get(this, "squad_icon")?, "gotoAndStop", &[Number(1.0)])?;
                }
            }
            if !u.path(this, &["_data", "color"])?.missing() {
                u.set(
                    u.get(this, "ui_name")?,
                    "textColor",
                    u.path(this, &["_data", "color"])?,
                )?;
            }
            if ((!u.get(this, "board")?.missing()) && (!u.path(this, &["_data", "id"])?.missing()))
                && (u.truth(u.send(
                    u.get(this, "board")?,
                    "isFrozen",
                    &[Number(f64::from(u.int(u.path(this, &["_data", "id"])?)))],
                )?))
            {
                u.set(u.get(this, "ui_name")?, "textColor", Number(6734591.0))?;
            }
        } else {
            if u.truth(u.get(this, "ui_score")?) {
                u.set(u.get(this, "ui_score")?, "text", u.text(""))?;
            }
            u.set(u.get(this, "ui_name")?, "text", u.text(""))?;
            u.set(u.get(this, "ui_kills")?, "text", u.text(""))?;
            u.set(u.get(this, "ui_deaths")?, "text", u.text(""))?;
            u.set(u.get(this, "ui_rank")?, "text", u.text(""))?;
            if u.truth(u.get(this, "squad_icon")?) {
                u.set(u.get(this, "squad_icon")?, "visible", Flag(false))?;
                u.send(u.get(this, "squad_icon")?, "gotoAndStop", &[Number(1.0)])?;
            }
        }
        Ok(Undefined)
    }

    fn get_names_only(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "board")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["board", "namesOnly"])?
            }
        })))
    }

    fn get_board(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if !u.get(this, "owner")?.missing() {
            u.cast(
                u.path(this, &["owner", "parent"])?,
                u.class("survarium.controls.PlayerList")?,
            )
        } else {
            Null
        })
    }

    fn show_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        u.set(
            u.get(this, "ui_kills")?,
            "visible",
            u.set(
                u.get(this, "ui_deaths")?,
                "visible",
                u.set(u.get(this, "ui_rank")?, "visible", shown)?,
            )?,
        )?;
        if u.truth(u.get(this, "ui_score")?) {
            u.set(u.get(this, "ui_score")?, "visible", shown)?;
        }
        if u.equals(u.get(this, "_nameWidth")?, Number(0.0)) {
            u.set(this, "_nameWidth", u.path(this, &["ui_name", "width"])?)?;
        }
        u.set(
            u.get(this, "ui_name")?,
            "width",
            if u.truth(shown) {
                u.get(this, "_nameWidth")?
            } else {
                Number(
                    (u.number(u.send(this, "columnsRight", &[])?))
                        - (u.number(u.path(this, &["ui_name", "x"])?)),
                )
            },
        )?;
        Ok(Undefined)
    }

    fn columns_right(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut column: Value;
        let mut right =
            Number(u.number(u.plus(u.path(this, &["ui_name", "x"])?, u.get(this, "_nameWidth")?)));
        {
            let iteration_values = u.list(&[
                u.get(this, "ui_kills")?,
                u.get(this, "ui_deaths")?,
                u.get(this, "ui_rank")?,
                u.get(this, "ui_score")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                column = u.at(iteration_values, key_of)?;
                if u.truth(column) {
                    right = Number(u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[right, u.plus(u.get(column, "x")?, u.get(column, "width")?)],
                    )?));
                }
            }
        }
        Ok(Number(u.number(right)))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK PlayerListItemRenderer "),
                u.get(this, "index")?,
                u.text(", "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateData", &[])?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(
            this,
            "_focusable",
            u.set(
                this,
                "tabEnabled",
                u.set(
                    this,
                    "tabChildren",
                    u.set(this, "mouseChildren", Flag(false))?,
                )?,
            )?,
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "doubleClickEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_nameWidth", Number(0.0))?;
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        Ok(Undefined)
    }
}

pub mod player_profile_base {
    use super::*;
    pub const PLAYER_PROFILE_BASE: Panel = Panel {
        name: "survarium.controls.PlayerProfileBase",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["survarium.interfaces.IPlayerProfile"],
        shared: &[],
        instance: &[
            Field("profileItems", Kind::Any),
            Field("_inventory", Kind::Reference),
            Field("_ammoBags", Kind::Int),
            Field("_pocketSize", Kind::Int),
            Field("_profileId", Kind::Int),
            Field("_profiles", Kind::Reference),
            Read("profileId", get_profile_id),
            Method("registerInventory", register_inventory),
            Method("updateAmmoBags", update_ammo_bags),
            Method("getAmmoBags", get_ammo_bags),
            Method("updatePocketSize", update_pocket_size),
            Method("getPocketSize", get_pocket_size),
            Method("updateSlots", update_slots),
            Method("setupProfiles", setup_profiles),
            Method("getItemData", get_item_data),
            Method("handleUnresolvedItem", handle_unresolved_item),
            Method("fillProfileItems", fill_profile_items),
            Method("createItem", create_item),
            Method("init", init),
        ],
        start: None,
        create: Some(build),
    };

    fn get_profile_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_profileId")?))))
    }

    fn register_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let inventory = Value::arg(args, 0);
        u.set(this, "_inventory", inventory)?;
        Ok(Undefined)
    }

    fn update_ammo_bags(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ammo_bags = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_ammoBags", ammo_bags)?;
        Ok(Undefined)
    }

    fn get_ammo_bags(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_ammoBags")?) as u32)))
    }

    fn update_pocket_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pocket_size = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_pocketSize", pocket_size)?;
        Ok(Undefined)
    }

    fn get_pocket_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_pocketSize")?) as u32)))
    }

    fn update_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let artifact_slots = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let item_slots = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "profileItems")?,
            "openSlots",
            &[item_slots, artifact_slots],
        )?;
        Ok(Undefined)
    }

    fn setup_profiles(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let profiles = Value::arg(args, 0);
        u.set(this, "_profiles", profiles)?;
        Ok(Undefined)
    }

    fn get_item_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.send(u.get(this, "_inventory")?, "createItemData", &[item])
    }

    fn handle_unresolved_item(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn fill_profile_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let profile = Value::arg(args, 0);

        let mut item: Value;
        let mut base_data: Value;
        let mut item_data: Value;
        u.set(this, "_profileId", u.get(profile, "profileId")?)?;
        let items = u.get(profile, "items")?;
        let profile_item_list = u.construct(u.class("Array")?, &[])?;
        let count = Number(f64::from(u.int(u.get(items, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            item = u.at(items, i)?;
            u.send(u.class("survarium.Util")?, "logObject", &[item])?;
            base_data = u.send(this, "getItemData", &[item])?;
            if !(u.truth(base_data)) {
                u.send(this, "handleUnresolvedItem", &[item])?;
            } else {
                item_data = u.send(this, "createItem", &[item, base_data])?;
                u.send(profile_item_list, "push", &[item_data])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if !u.get(profile, "item_slots")?.missing() {
            u.send(
                u.get(this, "profileItems")?,
                "openSlots",
                &[
                    u.get(profile, "item_slots")?,
                    u.get(profile, "artifact_slots")?,
                ],
            )?;
        }
        u.set(
            u.get(this, "profileItems")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[profile_item_list],
            )?,
        )?;
        Ok(Undefined)
    }

    fn create_item(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let base_data = Value::arg(args, 1);

        let item_data = u.send(base_data, "clone", &[])?;
        if !u.get(item, "enabled")?.missing() {
            u.set(item_data, "enabled", u.get(item, "enabled")?)?;
        } else {
            u.set(item_data, "enabled", Flag(true))?;
        }
        u.set(
            item_data,
            "value",
            if u.truth(u.get(item_data, "isStack")?) {
                u.get(item, "condition_or_stack")?
            } else {
                u.get(base_data, "value")?
            },
        )?;
        u.set(item_data, "slotId", u.get(item, "slotId")?)?;
        Ok(item_data)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "init")?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(
            this,
            "addEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "init")?],
        )?;
        Ok(Undefined)
    }
}

pub mod player_row_menu {
    use super::*;
    pub const PLAYER_ROW_MENU: Panel = Panel {
        name: "survarium.controls.PlayerRowMenu",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("CLOSED", Kind::String),
            Field("ASKING", Kind::String),
            Field("OPEN", Kind::String),
            Field("SENDING", Kind::String),
            Field("TOLD", Kind::String),
            Field("ADD_FRIEND", Kind::Reference),
            Field("MUTES", Kind::Reference),
            Field("VOICE_MUTE", Kind::Reference),
            Field("VOICE_UNMUTE", Kind::Reference),
            Field("ROW", Kind::Number),
            Field("PAD", Kind::Number),
            Field("MIN_WIDTH", Kind::Number),
            Method("rowAt", row_at),
        ],
        instance: &[
            Field("call", Kind::Reference),
            Field("_list", Kind::Reference),
            Field("_state", Kind::String),
            Field("_row", Kind::Reference),
            Field("_sent", Kind::Reference),
            Field("_voice", Kind::Reference),
            Field("_format", Kind::Reference),
            Field("_embed", Kind::Boolean),
            Read("state", get_state),
            Method("onRowClick", on_row_click),
            Method("ask", ask),
            Method("offered", offered),
            Method("voiceOffered", voice_offered),
            Method("voiceMuted", voice_muted),
            Method("requested", requested),
            Method("muted", muted),
            Method("answered", answered),
            Method("tell", tell),
            Method("close", close),
            Method("clear", clear),
            Method("choose", choose),
            Method("draw", draw),
            Method("makeChoice", make_choice),
            Method("paint", paint),
            Method("listen", listen),
            Method("onStageDown", on_stage_down),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_state")?, Kind::String))
    }

    fn on_row_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let button = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
        if (button.missing()) || (!u.equals(u.get(button, "buttonIdx")?, Number(1.0))) {
            return Ok(Undefined);
        }
        let row = u.send(
            u.class("survarium.controls.PlayerRowMenu")?,
            "rowAt",
            &[u.cast(u.get(e, "target")?, u.class("DisplayObject")?)],
        )?;
        if ((row.missing()) || (u.truth(u.get(row, "isLocal")?))) || (u.get(row, "id")?.missing()) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "ask",
            &[
                row,
                if u.truth(u.get(this, "parent")?) {
                    u.path(this, &["parent", "mouseX"])?
                } else {
                    Number(0.0)
                },
                if u.truth(u.get(this, "parent")?) {
                    u.path(this, &["parent", "mouseY"])?
                } else {
                    Number(0.0)
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn row_at(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut target = Value::arg(args, 0);

        while (!target.missing())
            && (!(u.is(target, u.class("survarium.controls.PlayerListRenderer")?)))
        {
            u.iteration()?;
            target = u.get(target, "parent")?;
        }
        Ok(if u.truth(target) {
            u.get(
                u.cast(target, u.class("survarium.controls.PlayerListRenderer")?),
                "data",
            )?
        } else {
            Null
        })
    }

    fn ask(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        let at_x = Number(u.number(Value::arg(args, 1)));
        let at_y = Number(u.number(Value::arg(args, 2)));
        u.send(this, "close", &[])?;
        u.set(this, "_row", row)?;
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "ASKING")?,
        )?;
        u.set(this, "x", at_x)?;
        u.set(this, "y", at_y)?;
        u.send(
            this,
            "call",
            &[u.text("srp_voice_menu"), u.string(u.get(row, "id")?)],
        )?;
        u.send(
            this,
            "call",
            &[u.text("srp_player_menu"), u.string(u.get(row, "id")?)],
        )?;
        Ok(Undefined)
    }

    fn offered(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let add_friend = Flag(u.truth(Value::arg(args, 1)));
        let mute = Flag(u.truth(Value::arg(args, 2)));
        let muted = Number(f64::from(u.int(Value::arg(args, 3)) as u32));

        let mut choice0: Value;
        if (!u.equals(
            u.get(this, "_state")?,
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "ASKING")?,
        )) || (!u.equals(
            Number(f64::from(u.int(u.path(this, &["_row", "id"])?) as u32)),
            place,
        )) {
            return Ok(Undefined);
        }
        let entries = u.list(&[]);
        if u.truth(add_friend) {
            u.send(
                entries,
                "push",
                &[u.get(u.class("survarium.controls.PlayerRowMenu")?, "ADD_FRIEND")?],
            )?;
        }
        if u.truth(mute) {
            {
                let iteration_values =
                    u.get(u.class("survarium.controls.PlayerRowMenu")?, "MUTES")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    choice0 = u.at(iteration_values, key_of)?;
                    if !u.equals(u.get(choice0, "choice")?, u.string(muted)) {
                        u.send(entries, "push", &[choice0])?;
                    }
                }
            }
        }
        if u.truth(u.get(this, "_voice")?) {
            u.send(entries, "push", &[u.get(this, "_voice")?])?;
        }
        if u.equals(u.get(entries, "length")?, Number(0.0)) {
            u.send(this, "close", &[])?;
            return Ok(Undefined);
        }
        u.send(this, "draw", &[entries])?;
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "OPEN")?,
        )?;
        u.send(this, "listen", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn voice_offered(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offered = Flag(u.truth(Value::arg(args, 1)));
        let muted = Flag(u.truth(Value::arg(args, 2)));
        if (!u.equals(
            u.get(this, "_state")?,
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "ASKING")?,
        )) || (!u.equals(
            Number(f64::from(u.int(u.path(this, &["_row", "id"])?) as u32)),
            place,
        )) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_voice",
            if !(u.truth(offered)) {
                Null
            } else {
                if u.truth(muted) {
                    u.get(u.class("survarium.controls.PlayerRowMenu")?, "VOICE_UNMUTE")?
                } else {
                    u.get(u.class("survarium.controls.PlayerRowMenu")?, "VOICE_MUTE")?
                }
            },
        )?;
        Ok(Undefined)
    }

    fn voice_muted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let done = Flag(u.truth(Value::arg(args, 1)));
        if !(u.truth(u.send(
            this,
            "answered",
            &[
                place,
                u.path(
                    u.class("survarium.controls.PlayerRowMenu")?,
                    &["VOICE_MUTE", "method"],
                )?,
            ],
        )?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "tell",
            &[if !(u.truth(done)) {
                u.text("st_srp_hud_voice_not_muted")
            } else {
                if u.equals(u.path(this, &["_sent", "choice"])?, u.text("0")) {
                    u.text("st_srp_hud_voice_unmuted")
                } else {
                    u.text("st_srp_hud_voice_muted")
                }
            }],
        )?;
        Ok(Undefined)
    }

    fn requested(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let sent = Flag(u.truth(Value::arg(args, 1)));
        if !(u.truth(u.send(
            this,
            "answered",
            &[
                place,
                u.path(
                    u.class("survarium.controls.PlayerRowMenu")?,
                    &["ADD_FRIEND", "method"],
                )?,
            ],
        )?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "tell",
            &[if u.truth(sent) {
                u.text("st_srp_hud_friend_sent")
            } else {
                u.text("st_srp_hud_friend_not_sent")
            }],
        )?;
        Ok(Undefined)
    }

    fn muted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let sent = Flag(u.truth(Value::arg(args, 1)));
        if !(u.truth(u.send(this, "answered", &[place, u.text("srp_chat_mute")])?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "tell",
            &[if !(u.truth(sent)) {
                u.text("st_srp_hud_mute_not_sent")
            } else {
                if u.equals(u.path(this, &["_sent", "choice"])?, u.text("0")) {
                    u.text("st_srp_hud_unmuted")
                } else {
                    u.text("st_srp_hud_muted")
                }
            }],
        )?;
        Ok(Undefined)
    }

    fn answered(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let method = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.equals(
                    u.get(this, "_state")?,
                    u.get(u.class("survarium.controls.PlayerRowMenu")?, "SENDING")?,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        Number(f64::from(u.int(u.path(this, &["_row", "id"])?) as u32)),
                        place,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_sent", "method"])?, method))
            }
        })))
    }

    fn tell(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(this, "draw", &[u.list(&[u.record(&[("key", key)])])])?;
        u.set(this, "_sent", Null)?;
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "TOLD")?,
        )?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "listen", &[Flag(false)])?;
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "CLOSED")?,
        )?;
        u.set(this, "_row", Null)?;
        u.set(this, "_sent", Null)?;
        u.set(this, "_voice", Null)?;
        u.set(this, "visible", Flag(false))?;
        u.send(this, "clear", &[])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        while u.compare(
            u.get(this, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(this, "removeChildAt", &[Number(0.0)])?;
        }
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        Ok(Undefined)
    }

    fn choose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let entry = Value::arg(args, 0);
        if !u.equals(
            u.get(this, "_state")?,
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "OPEN")?,
        ) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "SENDING")?,
        )?;
        u.set(this, "_sent", entry)?;
        if !u.get(entry, "choice")?.missing() {
            u.send(
                this,
                "call",
                &[
                    u.get(entry, "method")?,
                    u.string(u.path(this, &["_row", "id"])?),
                    u.get(entry, "choice")?,
                ],
            )?;
        } else {
            u.send(
                this,
                "call",
                &[
                    u.get(entry, "method")?,
                    u.string(u.path(this, &["_row", "id"])?),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let entries = Value::arg(args, 0);

        let mut entry: Value;
        let mut field: Value;

        let mut item: Value;
        u.send(this, "clear", &[])?;
        let mut width =
            Number(u.number(u.get(u.class("survarium.controls.PlayerRowMenu")?, "MIN_WIDTH")?));
        let fields = u.list(&[]);
        {
            let iteration_values = entries;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                field = u.construct(u.class("TextField")?, &[])?;
                u.set(field, "defaultTextFormat", u.get(this, "_format")?)?;
                u.set(field, "embedFonts", u.get(this, "_embed")?)?;
                u.set(field, "selectable", Flag(false))?;
                u.set(field, "mouseEnabled", Flag(false))?;
                u.set(
                    field,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
                )?;
                u.set(
                    field,
                    "text",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.get(entry, "key")?],
                    )?,
                )?;
                width = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        width,
                        u.add(&[
                            u.get(field, "textWidth")?,
                            Number(
                                (2.0)
                                    * (u.number(u.get(
                                        u.class("survarium.controls.PlayerRowMenu")?,
                                        "PAD",
                                    )?)),
                            ),
                            Number(4.0),
                        ]),
                    ],
                )?));
                u.send(fields, "push", &[field])?;
            }
        }
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(5921370.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(1315860.0), Number(0.92)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                width,
                u.plus(
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PlayerRowMenu")?, "ROW")?))
                            * (u.number(u.get(entries, "length")?)),
                    ),
                    Number(4.0),
                ),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(entries, "length")?, Comparison::Less) {
            u.iteration()?;
            item = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                item,
                "y",
                u.plus(
                    Number(2.0),
                    Number(
                        (u.number(u.get(u.class("survarium.controls.PlayerRowMenu")?, "ROW")?))
                            * (u.number(i)),
                    ),
                ),
            )?;
            u.send(this, "paint", &[item, width, Flag(false)])?;
            u.set(
                u.at(fields, i)?,
                "x",
                u.get(u.class("survarium.controls.PlayerRowMenu")?, "PAD")?,
            )?;
            u.set(
                u.at(fields, i)?,
                "y",
                Number(
                    ((u.number(u.get(u.class("survarium.controls.PlayerRowMenu")?, "ROW")?))
                        - (u.number(u.get(u.at(fields, i)?, "height")?)))
                        / (2.0),
                ),
            )?;
            u.send(item, "addChild", &[u.at(fields, i)?])?;
            if u.truth(u.get(u.at(entries, i)?, "method")?) {
                u.send(this, "makeChoice", &[item, width, u.at(entries, i)?])?;
            } else {
                u.set(item, "mouseEnabled", Flag(false))?;
            }
            u.send(this, "addChild", &[item])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn make_choice_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paint",
            &[u.get(outer, "item")?, u.get(outer, "width")?, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn make_choice_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paint",
            &[u.get(outer, "item")?, u.get(outer, "width")?, Flag(false)],
        )?;
        Ok(Undefined)
    }

    fn make_choice_callback_3(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let button = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
        if (button.missing()) || (u.equals(u.get(button, "buttonIdx")?, Number(0.0))) {
            u.send(u.get(outer, "$this")?, "choose", &[u.get(outer, "entry")?])?;
        }
        Ok(Undefined)
    }

    fn make_choice(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("item", Value::arg(args, 0)),
            ("width", Number(u.number(Value::arg(args, 1)))),
            ("entry", Value::arg(args, 2)),
        ]);
        u.set(u.get(scope, "item")?, "buttonMode", Flag(true))?;
        u.send(
            u.get(scope, "item")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.bind(scope, make_choice_callback),
            ],
        )?;
        u.send(
            u.get(scope, "item")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                u.bind(scope, make_choice_callback_2),
            ],
        )?;
        u.send(
            u.get(scope, "item")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.bind(scope, make_choice_callback_3),
            ],
        )?;
        Ok(Undefined)
    }

    fn paint(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));
        let lit = Flag(u.truth(Value::arg(args, 2)));
        u.send(u.get(item, "graphics")?, "clear", &[])?;
        u.send(
            u.get(item, "graphics")?,
            "beginFill",
            &[
                if u.truth(lit) {
                    Number(3947580.0)
                } else {
                    Number(1315860.0)
                },
                if u.truth(lit) {
                    Number(1.0)
                } else {
                    Number(0.01)
                },
            ],
        )?;
        u.send(
            u.get(item, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                Number(0.0),
                Number((u.number(width)) - (2.0)),
                u.get(u.class("survarium.controls.PlayerRowMenu")?, "ROW")?,
            ],
        )?;
        u.send(u.get(item, "graphics")?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let on = Flag(u.truth(Value::arg(args, 0)));
        if u.get(this, "stage")?.missing() {
            return Ok(Undefined);
        }
        if u.truth(on) {
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onStageDown")?,
                ],
            )?;
        } else {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onStageDown")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_stage_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let target = u.cast(u.get(e, "target")?, u.class("DisplayObject")?);
        let shown = Flag(u.truth({
            let test = Flag(u.equals(
                u.get(this, "_state")?,
                u.get(u.class("survarium.controls.PlayerRowMenu")?, "OPEN")?,
            ));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.get(this, "_state")?,
                    u.get(u.class("survarium.controls.PlayerRowMenu")?, "TOLD")?,
                ))
            }
        }));
        if (u.truth(shown))
            && (!((!target.missing()) && (u.truth(u.send(this, "contains", &[target])?))))
        {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CLOSED", u.text("closed"))?;
        u.set(this, "ASKING", u.text("asking"))?;
        u.set(this, "OPEN", u.text("open"))?;
        u.set(this, "SENDING", u.text("sending"))?;
        u.set(this, "TOLD", u.text("told"))?;
        u.set(
            this,
            "ADD_FRIEND",
            u.record(&[
                ("key", u.text("st_srp_hud_add_friend")),
                ("method", u.text("srp_add_friend")),
            ]),
        )?;
        u.set(
            this,
            "MUTES",
            u.list(&[
                u.record(&[
                    ("key", u.text("st_srp_hud_mute_hide")),
                    ("method", u.text("srp_chat_mute")),
                    ("choice", u.text("1")),
                ]),
                u.record(&[
                    ("key", u.text("st_srp_hud_mute_mask")),
                    ("method", u.text("srp_chat_mute")),
                    ("choice", u.text("2")),
                ]),
                u.record(&[
                    ("key", u.text("st_srp_hud_unmute")),
                    ("method", u.text("srp_chat_mute")),
                    ("choice", u.text("0")),
                ]),
            ]),
        )?;
        u.set(
            this,
            "VOICE_MUTE",
            u.record(&[
                ("key", u.text("st_srp_hud_voice_mute")),
                ("method", u.text("srp_voice_mute")),
                ("choice", u.text("1")),
            ]),
        )?;
        u.set(
            this,
            "VOICE_UNMUTE",
            u.record(&[
                ("key", u.text("st_srp_hud_voice_unmute")),
                ("method", u.text("srp_voice_mute")),
                ("choice", u.text("0")),
            ]),
        )?;
        u.set(this, "ROW", Number(24.0))?;
        u.set(this, "PAD", Number(8.0))?;
        u.set(this, "MIN_WIDTH", Number(140.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);

        u.set(this, "call", u.get(u.class("ExternalInterface")?, "call")?)?;
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.PlayerRowMenu")?, "CLOSED")?,
        )?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_list", list)?;
        let source = if u.truth(u.get(list, "team1")?) {
            u.get(list, "team1")?
        } else {
            u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?
        };
        u.set(this, "_embed", u.get(source, "embedFonts")?)?;
        u.set(
            this,
            "_format",
            if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
                u.send(source, "getTextFormat", &[])?
            } else {
                u.get(source, "defaultTextFormat")?
            },
        )?;
        u.set(u.get(this, "_format")?, "size", Number(15.0))?;
        u.set(u.get(this, "_format")?, "color", Number(16777215.0))?;
        u.set(u.get(this, "_format")?, "align", u.text("left"))?;
        u.send(
            u.get(list, "team1list")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onRowClick")?,
                Flag(true),
            ],
        )?;
        u.send(
            u.get(list, "team2list")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onRowClick")?,
                Flag(true),
            ],
        )?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod quick_item_renderer {
    use super::*;
    pub const QUICK_ITEM_RENDERER: Panel = Panel {
        name: "survarium.controls.QuickItemRenderer",
        base: "scaleform.clik.controls.DragSlot",
        interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
        shared: &[Field("MIN_KEY_SIZE", Kind::Number)],
        instance: &[
            Field("_index", Kind::Uint),
            Field("_icon", Kind::Uint),
            Field("_timer", Kind::Reference),
            Field("_timer_text", Kind::Reference),
            Field("_owner", Kind::Reference),
            Field("_selectable", Kind::Boolean),
            Field("_selected", Kind::Boolean),
            Field("_highlighted", Kind::Boolean),
            Field("_run_st", Kind::Int),
            Field("_run_end", Kind::Int),
            Field("keyBind", Kind::Reference),
            Field("count", Kind::Reference),
            Field("cooldDownTx", Kind::Reference),
            Field("overCooldown", Kind::Reference),
            Field("count_timer", Kind::Reference),
            Field("artifact_background", Kind::Reference),
            Field("timerBack", Kind::Reference),
            Field("background", Kind::Reference),
            Field("glow", Kind::Reference),
            Field("_lastCount", Kind::Int),
            Field("_lastTimer", Kind::Int),
            Field("_lastId", Kind::Int),
            Field("_bitmapColored", Kind::Boolean),
            Field("_timerColor", Kind::Uint),
            Field("_timerFilters", Kind::Reference),
            Field("_boostedFilters", Kind::Reference),
            Write("content", set_content),
            Read("owner", get_owner),
            Write("owner", set_owner),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("highlighted", get_highlighted),
            Write("highlighted", set_highlighted),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Write("disabled", set_disabled),
            Read("disabled", get_disabled),
            Write("enabled", set_enabled),
            Read("data", get_data),
            Write("data", set_data),
            Read("index", get_index),
            Write("index", set_index),
            Method("setListData", set_list_data),
            Method("setData", set_data_2),
            Method("toString", to_string),
            Method("updateSlot", update_slot),
            Method("drawSegment", draw_segment),
            Field("_keyBox", Kind::Reference),
            Field("_countBox", Kind::Reference),
            Method("showKey", show_key),
            Method("showCount", show_count),
            Method("oneLine", one_line),
            Method("configUI", config_ui),
            Method("setState", set_state),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let container: Value;
        if !u.equals(value, u.get(this, "_content")?) {
            container = u.get(
                u.cast(u.get(this, "contentCanvas")?, u.class("MovieClip")?),
                "container",
            )?;
            if u.truth(u.get(this, "_content")?) {
                u.set(
                    u.path(this, &["_content", "transform"])?,
                    "colorTransform",
                    u.construct(u.class("ColorTransform")?, &[])?,
                )?;
                if u.truth(u.send(container, "contains", &[u.get(this, "_content")?])?) {
                    u.send(container, "removeChild", &[u.get(this, "_content")?])?;
                }
            }
            u.set(this, "_content", value)?;
            if u.get(this, "_content")?.missing() {
                return Ok(Undefined);
            }
            if !u.equals(u.get(this, "_content")?, this) {
                u.set(u.get(this, "_content")?, "x", Number(0.0))?;
                u.set(u.get(this, "_content")?, "y", Number(0.0))?;
                u.send(container, "addChild", &[u.get(this, "_content")?])?;
                u.set(u.get(this, "_content")?, "mouseChildren", Flag(false))?;
            }
        }
        Ok(Undefined)
    }

    fn get_owner(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_owner")
    }

    fn set_owner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_owner", value)?;
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selectable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        Ok(Undefined)
    }

    fn get_highlighted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_highlighted")?)))
    }

    fn set_highlighted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_highlighted", value)?;
        u.send(this, "setState", &[u.text("out")])?;
        Ok(Undefined)
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selected")?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selected", value)?;
        Ok(Undefined)
    }

    fn set_disabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "enabled", Flag(!(u.truth(value))))?;
        if u.equals(value, Flag(true)) {
            u.send(this, "setState", &[u.text("disabled")])?;
        } else {
            u.send(this, "setState", &[u.text("out")])?;
        }
        Ok(Undefined)
    }

    fn get_disabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!(u.truth(u.get(this, "enabled")?))))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(value)) {
            u.send(this, "setState", &[u.text("disabled")])?;
        }
        u.base_set(this, "scaleform.clik.controls.DragSlot", "enabled", value)?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        if ((u.truth(u.get(this, "_data")?)) && (!u.path(this, &["_data", "cooldown"])?.missing()))
            && (u.compare(
                u.path(this, &["_data", "cooldown"])?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            u.send(this, "setState", &[u.text("cooldown")])?;
        } else {
            u.send(this, "setState", &[u.text("def")])?;
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_index")?) as u32)))
    }

    fn set_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_index", value)?;
        u.set(this, "_descriptor", value)?;
        Ok(Undefined)
    }

    fn set_list_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list_data = Value::arg(args, 0);
        u.set(this, "index", u.get(list_data, "index")?)?;
        u.set(this, "selected", u.get(list_data, "selected")?)?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "data", data)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[QuickItemRenderer "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_scale: Value;
        let sec: Value;
        let content_container: Value;
        let mut gray_icon: Value;
        let boosted: Value;
        let phase: Value;
        let shade: Value;
        if !u.get(this, "_data")?.missing() {
            u.set(this, "enabled", u.path(this, &["_data", "enabled"])?)?;
            u.set(
                u.get(this, "artifact_background")?,
                "visible",
                Flag(u.equals(u.path(this, &["_data", "is_artefact"])?, Flag(true))),
            )?;
            if u.truth(u.path(this, &["_data", "enabled"])?) {
                u.set(this, "content", u.path(this, &["_data", "icon"])?)?;
                v_scale = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number((110.0) / (u.number(u.path(this, &["_content", "width"])?))),
                        Number((110.0) / (u.number(u.path(this, &["_content", "height"])?))),
                    ],
                )?));
                u.set(
                    u.get(this, "contentCanvas")?,
                    "scaleX",
                    Number((u.number(v_scale)) / (u.number(u.get(this, "scaleX")?))),
                )?;
                u.set(
                    u.get(this, "contentCanvas")?,
                    "scaleY",
                    u.path(this, &["contentCanvas", "scaleX"])?,
                )?;
                u.set(u.get(this, "contentCanvas")?, "y", Number(9.0))?;
                u.set(u.get(this, "contentCanvas")?, "x", Number(-11.0))?;
            } else {
                u.set(this, "content", Null)?;
            }
            if u.truth(u.get(this, "keyBind")?) {
                u.send(
                    this,
                    "showKey",
                    &[
                        if (u.truth(u.path(this, &["_data", "enabled"])?))
                            && (u.truth(u.path(this, &["_data", "hotkey"])?))
                        {
                            u.path(this, &["_data", "hotkey"])?
                        } else {
                            u.text("")
                        },
                    ],
                )?;
            }
            if u.truth(u.get(this, "count")?) {
                if !u.equals(
                    u.get(this, "_lastCount")?,
                    u.path(this, &["_data", "count"])?,
                ) {
                    if ((!u.equals(u.get(this, "_lastCount")?, Number(-1.0)))
                        && (!u.equals(
                            u.get(this, "_lastCount")?,
                            u.path(this, &["_data", "count"])?,
                        )))
                        && (u.equals(
                            u.get(this, "_lastId")?,
                            u.path(this, &["_data", "icon_id"])?,
                        ))
                        && u.truth(u.get(this, "contentCanvas")?)
                    {
                        u.send(
                            u.cast(u.get(this, "contentCanvas")?, u.class("MovieClip")?),
                            "gotoAndPlay",
                            &[u.text("glow")],
                        )?;
                    }
                    u.set(this, "_lastCount", u.path(this, &["_data", "count"])?)?;
                    u.set(this, "_lastId", u.path(this, &["_data", "icon_id"])?)?;
                }
                if (!u.path(this, &["_data", "wearPower"])?.missing())
                    && (u.truth(u.path(this, &["_data", "is_artefact"])?))
                {
                    u.send(
                        this,
                        "showCount",
                        &[if u.truth(u.path(this, &["_data", "previousPower"])?) {
                            u.add(&[
                                u.path(this, &["_data", "previousPower"])?,
                                u.text(" -> "),
                                u.path(this, &["_data", "wearPower"])?,
                            ])
                        } else {
                            u.path(this, &["_data", "wearPower"])?
                        }],
                    )?;
                } else if (u.compare(
                    u.path(this, &["_data", "count"])?,
                    Number(1.0),
                    Comparison::Greater,
                )) && (u.truth(u.path(this, &["_data", "enabled"])?))
                {
                    u.send(
                        this,
                        "showCount",
                        &[u.plus(u.text("x"), u.path(this, &["_data", "count"])?)],
                    )?;
                } else {
                    u.send(this, "showCount", &[u.text("")])?;
                }
            }
            if (!u.path(this, &["_data", "timer"])?.missing())
                || (u.compare(
                    u.path(this, &["_data", "activitySeconds"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                sec = Number(f64::from(u.int(
                    if u.compare(
                        u.path(this, &["_data", "activitySeconds"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ) {
                        Number(f64::from(
                            u.int(u.path(this, &["_data", "activitySeconds"])?),
                        ))
                    } else {
                        Number(f64::from(u.int(u.path(this, &["_data", "timer"])?)))
                    },
                )));
                content_container = u.cast(u.get(this, "contentCanvas")?, u.class("MovieClip")?);
                if !u.equals(sec, Number(0.0)) {
                    u.set(
                        u.get(this, "count_timer")?,
                        "text",
                        u.send(u.class("survarium.Util")?, "getZeroString", &[sec])?,
                    )?;
                    boosted =
                        Flag(u.equals(u.path(this, &["_data", "activityPhase"])?, Number(4.0)));
                    u.set(
                        u.get(this, "count_timer")?,
                        "textColor",
                        if u.truth(boosted) {
                            Number(10279150.0)
                        } else {
                            u.get(this, "_timerColor")?
                        },
                    )?;
                    u.set(
                        u.get(this, "count_timer")?,
                        "filters",
                        if u.truth(boosted) {
                            u.get(this, "_boostedFilters")?
                        } else {
                            u.get(this, "_timerFilters")?
                        },
                    )?;
                    u.set(u.get(this, "timerBack")?, "visible", Flag(true))?;
                    if ((u.truth(u.path(this, &["_data", "is_artefact"])?))
                        && (u.truth(content_container)))
                        && ((u.compare(
                            u.get(content_container, "currentFrame")?,
                            Number(11.0),
                            Comparison::Less,
                        )) || (u
                            .equals(u.get(content_container, "currentFrame")?, Number(20.0))))
                        && !u.equals(u.get(this, "_lastTimer")?, sec)
                    {
                        if ((!u.equals(u.get(this, "_lastTimer")?, Number(-1.0)))
                            && (!u.equals(u.get(this, "_lastTimer")?, sec)))
                            && (u.equals(
                                u.get(this, "_lastId")?,
                                u.path(this, &["_data", "icon_id"])?,
                            ))
                            && u.truth(content_container)
                        {
                            u.send(
                                content_container,
                                "gotoAndPlay",
                                &[u.text("glow_container")],
                            )?;
                        }
                        u.set(this, "_lastTimer", sec)?;
                        u.set(this, "_lastId", u.path(this, &["_data", "icon_id"])?)?;
                    }
                } else {
                    if u.truth(u.path(this, &["_data", "grayIcon"])?) {
                        gray_icon = u.path(this, &["_data", "grayIcon"])?;
                        u.set(this, "content", gray_icon)?;
                    }
                    u.set(u.get(this, "count_timer")?, "text", u.text(""))?;
                    u.set(u.get(this, "timerBack")?, "visible", Flag(false))?;
                    if (u.truth(content_container))
                        && (u.compare(
                            u.get(content_container, "currentFrame")?,
                            Number(10.0),
                            Comparison::Greater,
                        ))
                    {
                        u.send(content_container, "gotoAndStop", &[Number(1.0)])?;
                    }
                }
            } else {
                content_container = u.cast(u.get(this, "contentCanvas")?, u.class("MovieClip")?);
                if (u.truth(content_container))
                    && (u.compare(
                        u.get(content_container, "currentFrame")?,
                        Number(10.0),
                        Comparison::Greater,
                    ))
                {
                    u.send(content_container, "gotoAndStop", &[Number(1.0)])?;
                }
                u.set(u.get(this, "count_timer")?, "text", u.text(""))?;
                u.set(u.get(this, "timerBack")?, "visible", Flag(false))?;
            }
            if (!u.path(this, &["_data", "cooldown"])?.missing())
                && (u.compare(
                    u.path(this, &["_data", "cooldown"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                if u.truth(u.get(this, "overCooldown")?) {
                    u.set(u.get(this, "overCooldown")?, "alpha", Number(0.3))?;
                    u.send(u.get(this, "overCooldown")?, "gotoAndStop", &[Number(1.0)])?;
                    u.set(u.get(this, "overCooldown")?, "rotation", Number(-90.0))?;
                    u.send(
                        this,
                        "drawSegment",
                        &[
                            u.get(this, "overCooldown")?,
                            Number(6.0),
                            Number(-11.0),
                            Number(34.0),
                            Number(1.0),
                            Number(
                                ((u.number(u.path(this, &["_data", "cooldown"])?)) / (100.0))
                                    * (360.0),
                            ),
                        ],
                    )?;
                }
                if u.truth(u.path(this, &["_data", "grayIcon"])?) {
                    gray_icon = u.path(this, &["_data", "grayIcon"])?;
                    u.set(this, "content", gray_icon)?;
                }
            } else {
                if u.truth(u.get(this, "overCooldown")?) {
                    u.send(u.path(this, &["overCooldown", "graphics"])?, "clear", &[])?;
                }
                if (((((!u.equals(u.path(this, &["_data", "icon_id"])?, Number(13.0)))
                    && (!u.equals(u.path(this, &["_data", "icon_id"])?, Number(42.0))))
                    && (!u.equals(u.path(this, &["_data", "icon_id"])?, Number(67.0))))
                    && (!u.equals(u.path(this, &["_data", "icon_id"])?, Number(74.0))))
                    && (!u.equals(u.path(this, &["_data", "icon_id"])?, Number(110.0))))
                    && (!u.equals(u.path(this, &["_data", "icon_id"])?, Number(113.0)))
                {
                    u.send(this, "setState", &[u.text("def")])?;
                    if u.truth(u.path(this, &["_data", "grayIcon"])?) {
                        u.set(this, "content", u.path(this, &["_data", "icon"])?)?;
                    }
                }
            }
        } else {
            u.set(this, "content", Null)?;
            if u.truth(u.get(this, "overCooldown")?) {
                u.send(u.path(this, &["overCooldown", "graphics"])?, "clear", &[])?;
            }
            u.set(this, "_lastCount", Number(-1.0))?;
            u.set(this, "_lastTimer", Number(-1.0))?;
            u.set(this, "_lastId", Number(-1.0))?;
            if u.truth(u.get(this, "keyBind")?) {
                u.set(u.get(this, "keyBind")?, "text", u.text(""))?;
            }
            if u.truth(u.get(this, "count")?) {
                u.send(this, "showCount", &[u.text("")])?;
            }
            if u.truth(u.get(this, "count_timer")?) {
                u.set(u.get(this, "count_timer")?, "text", u.text(""))?;
            }
            if u.truth(u.get(this, "timerBack")?) {
                u.set(u.get(this, "timerBack")?, "visible", Flag(false))?;
            }
        }
        if u.truth(u.get(this, "_content")?) {
            phase = Number(f64::from(u.int(if u.truth(u.get(this, "_data")?) {
                Number(f64::from(
                    u.int(u.path(this, &["_data", "activityPhase"])?) as u32
                ))
            } else {
                Number(0.0)
            }) as u32));
            if u.equals(phase, Number(3.0)) {
                u.set(
                    u.path(this, &["_content", "transform"])?,
                    "colorTransform",
                    u.construct(
                        u.class("ColorTransform")?,
                        &[Number(1.0), Number(0.3), Number(0.3)],
                    )?,
                )?;
            } else {
                shade = Number(u.number(if u.equals(phase, Number(1.0)) {
                    Number(0.5)
                } else {
                    Number(1.0)
                }));
                u.set(
                    u.path(this, &["_content", "transform"])?,
                    "colorTransform",
                    u.construct(u.class("ColorTransform")?, &[shade, shade, shade])?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn draw_segment(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let r = Number(u.number(Value::arg(args, 3)));
        let mut a_start = Number(u.number(Value::arg(args, 4)));
        let mut a_end = Number(u.number(Value::arg(args, 5)));
        let mut step = Number(u.number(args.get(6).copied().unwrap_or(Number(10.0))));

        let degrees_per_radian = Number((u.number(u.get(u.class("Math")?, "PI")?)) / (180.0));
        a_start = Number((u.number(a_start)) * (u.number(degrees_per_radian)));
        a_end = Number((u.number(a_end)) * (u.number(degrees_per_radian)));
        step = Number((u.number(step)) * (u.number(degrees_per_radian)));
        u.send(u.get(target, "graphics")?, "clear", &[])?;
        u.send(u.get(target, "graphics")?, "moveTo", &[x, y])?;
        u.send(
            u.get(target, "graphics")?,
            "beginFill",
            &[Number(16777215.0), Number(1.0)],
        )?;
        let mut theta = Number(u.number(a_start));
        while u.compare(theta, a_end, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(target, "graphics")?,
                "lineTo",
                &[
                    u.plus(
                        x,
                        Number(
                            (u.number(r))
                                * (u.number(u.send(u.class("Math")?, "cos", &[theta])?)),
                        ),
                    ),
                    u.plus(
                        y,
                        Number(
                            (u.number(r))
                                * (u.number(u.send(u.class("Math")?, "sin", &[theta])?)),
                        ),
                    ),
                ],
            )?;
            theta = Number(u.number(u.plus(
                theta,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[step, Number((u.number(a_end)) - (u.number(theta)))],
                )?,
            )));
        }
        u.send(
            u.get(target, "graphics")?,
            "lineTo",
            &[
                u.plus(
                    x,
                    Number((u.number(r)) * (u.number(u.send(u.class("Math")?, "cos", &[a_end])?))),
                ),
                u.plus(
                    y,
                    Number((u.number(r)) * (u.number(u.send(u.class("Math")?, "sin", &[a_end])?))),
                ),
            ],
        )?;
        u.send(u.get(target, "graphics")?, "lineTo", &[x, y])?;
        Ok(Undefined)
    }

    fn show_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            this,
            "_keyBox",
            u.send(
                this,
                "oneLine",
                &[u.get(this, "keyBind")?, u.get(this, "_keyBox")?, text],
            )?,
        )?;
        Ok(Undefined)
    }

    fn show_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            this,
            "_countBox",
            u.send(
                this,
                "oneLine",
                &[u.get(this, "count")?, u.get(this, "_countBox")?, text],
            )?,
        )?;
        Ok(Undefined)
    }

    fn one_line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let mut box_ = Value::arg(args, 1);
        let text = u.coerce(Value::arg(args, 2), Kind::String);

        if box_.missing() {
            box_ = u.record(&[
                ("x", u.get(field, "x")?),
                ("width", u.get(field, "width")?),
                (
                    "size",
                    Number(u.number(u.path(field, &["defaultTextFormat", "size"])?)),
                ),
            ]);
        }
        let format = u.get(field, "defaultTextFormat")?;
        u.set(format, "size", u.get(box_, "size")?)?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "NONE")?,
        )?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(field, "x", u.get(box_, "x")?)?;
        u.set(field, "width", u.get(box_, "width")?)?;
        u.set(field, "text", text)?;
        u.send(field, "setTextFormat", &[format])?;
        if (u.equals(text, u.text("")))
            || (u.compare(
                u.plus(u.get(field, "textWidth")?, Number(4.0)),
                u.get(box_, "width")?,
                Comparison::LessEqual,
            ))
        {
            return Ok(box_);
        }
        let cell = if !u.get(this, "background")?.missing() {
            u.send(u.get(this, "background")?, "getBounds", &[this])?
        } else {
            u.construct(
                u.class("Rectangle")?,
                &[
                    u.get(box_, "x")?,
                    Number(0.0),
                    u.get(box_, "width")?,
                    Number(0.0),
                ],
            )?
        };
        let column = Number(u.number(
            if (!u.get(this, "_owner")?.missing())
                && (u.compare(
                    u.path(this, &["_owner", "columnWidth"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                u.path(this, &["_owner", "columnWidth"])?
            } else {
                u.get(cell, "width")?
            },
        ));
        let left = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[u.get(cell, "left")?, u.get(box_, "x")?],
        )?));
        let room = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[u.get(box_, "width")?, Number((u.number(column)) - (2.0))],
        )?));
        let mut size = Number(u.number(u.get(box_, "size")?));
        while (u.compare(
            u.plus(u.get(field, "textWidth")?, Number(4.0)),
            room,
            Comparison::Greater,
        )) && (u.compare(
            size,
            u.get(
                u.class("survarium.controls.QuickItemRenderer")?,
                "MIN_KEY_SIZE",
            )?,
            Comparison::Greater,
        )) {
            u.iteration()?;
            size = Number((u.number(size)) - 1.0);
            u.set(format, "size", size)?;
            u.send(field, "setTextFormat", &[format])?;
        }
        let need = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                room,
                u.plus(
                    u.send(u.class("Math")?, "ceil", &[u.get(field, "textWidth")?])?,
                    Number(4.0),
                ),
            ],
        )?));
        let x = Number(u.number(
            if u.equals(
                u.get(format, "align")?,
                u.get(u.class("TextFormatAlign")?, "RIGHT")?,
            ) {
                Number(
                    (u.number(u.plus(u.get(box_, "x")?, u.get(box_, "width")?))) - (u.number(need)),
                )
            } else {
                if u.equals(
                    u.get(format, "align")?,
                    u.get(u.class("TextFormatAlign")?, "CENTER")?,
                ) {
                    u.plus(
                        u.get(box_, "x")?,
                        Number(((u.number(u.get(box_, "width")?)) - (u.number(need))) / (2.0)),
                    )
                } else {
                    u.get(box_, "x")?
                }
            },
        ));
        u.set(
            field,
            "x",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    left,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[x, Number((u.number(u.plus(left, room))) - (u.number(need)))],
                    )?,
                ],
            )?,
        )?;
        u.set(field, "width", need)?;
        Ok(box_)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.DragSlot", "configUI", &[])?;
        u.set(
            u.get(this, "count")?,
            "defaultTextFormat",
            u.send(u.get(this, "count")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "keyBind")?,
            "defaultTextFormat",
            u.send(u.get(this, "keyBind")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "count_timer")?,
            "defaultTextFormat",
            u.send(u.get(this, "count_timer")?, "getTextFormat", &[])?,
        )?;
        u.set(
            this,
            "_timerColor",
            Number(f64::from(
                u.int(u.path(this, &["count_timer", "defaultTextFormat", "color"])?) as u32,
            )),
        )?;
        u.set(
            this,
            "_timerFilters",
            u.path(this, &["count_timer", "filters"])?,
        )?;
        u.set(
            this,
            "_boostedFilters",
            u.send(
                u.get(this, "_timerFilters")?,
                "concat",
                &[u.list(&[u.construct(
                    u.class("GlowFilter")?,
                    &[
                        u.get(u.class("survarium.constants.Colors")?, "SPEED_BOOST_GLOW")?,
                        Number(0.6),
                        Number(6.0),
                        Number(6.0),
                        Number(1.5),
                        Number(2.0),
                    ],
                )?])],
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.base_send(
            this,
            "scaleform.clik.controls.DragSlot",
            "setState",
            &[state],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.DragSlot", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateSlot", &[])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MIN_KEY_SIZE", Number(8.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_timer",
            u.construct(u.class("Timer")?, &[Number(1000.0)])?,
        )?;
        u.set(
            this,
            "_timer_text",
            u.construct(u.class("Timer")?, &[Number(1000.0)])?,
        )?;
        u.set(this, "_selectable", Flag(true))?;
        u.set(this, "_lastCount", Number(-1.0))?;
        u.set(this, "_lastTimer", Number(-1.0))?;
        u.set(this, "_lastId", Number(-1.0))?;
        u.set(this, "_bitmapColored", Flag(true))?;
        u.base_init(this, "scaleform.clik.controls.DragSlot", &[])?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("def", u.list(&[u.text("default")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("cooldown", u.list(&[u.text("cooldown")])),
            ]),
        )?;
        u.set(u.get(this, "_timer")?, "repeatCount", Number(10.0))?;
        u.send(u.get(this, "_timer")?, "start", &[])?;
        u.set(u.get(this, "artifact_background")?, "visible", Flag(false))?;
        u.send(u.get(this, "glow")?, "gotoAndStop", &[Number(1.0)])?;
        if u.truth(u.get(this, "contentCanvas")?) {
            u.send(
                u.cast(u.get(this, "contentCanvas")?, u.class("MovieClip")?),
                "gotoAndStop",
                &[Number(1.0)],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod quick_slots {
    use super::*;
    pub const QUICK_SLOTS: Panel = Panel {
        name: "survarium.controls.QuickSlots",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("TANK_CELL", Kind::Uint),
            Field("ACTIVITY_INTERRUPTED", Kind::Uint),
            Field("ACTIVITY_BOOSTED", Kind::Uint),
            Field("ACTIVITY_WEAR", Kind::Uint),
            Field("ACTIVITY_WEAR_MASTER", Kind::Uint),
            Field("ACTIVITY_DISABLED", Kind::Uint),
            Field("WEAR_SWITCH_MS", Kind::Int),
            Method("powerLabel", power_label),
            Field("NATIVE_HUD_ICONS", Kind::Reference),
            Field("SRP_HUD_ICONS", Kind::Reference),
            Field("SRP_FIRST_CELL", Kind::Uint),
        ],
        instance: &[
            Field("layoutData", Kind::Reference),
            Field("slots_list", Kind::Reference),
            Field("_itemDescriptor", Kind::Reference),
            Field("_iconContainer", Kind::Reference),
            Field("_inventoryItems", Kind::Reference),
            Field("_slots_items", Kind::Reference),
            Field("_nativeSlots", Kind::Reference),
            Field("_activities", Kind::Reference),
            Method("setActivity", set_activity),
            Method("presentation", presentation),
            Field("_grayBitmaps", Kind::Reference),
            Field("otherRows", Kind::Uint),
            Field("hudIcons", Kind::Reference),
            Method("registerIconContainer", register_icon_container),
            Method("setGrayIcons", set_gray_icons),
            Method("fillSlot", fill_slot),
            Method("renderSlot", render_slot),
            Method("cellBounds", cell_bounds),
            Method("clean", clean),
            Method("fillSlots", fill_slots),
            Method("create_object", create_object),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn power_label(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let power = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let percent = Number((u.number(power)) / (10000.0));
        Ok(u.coerce(
            if u.compare(percent, Number(1.0), Comparison::Less) {
                u.text("<1%")
            } else {
                u.plus(u.send(u.class("Math")?, "round", &[percent])?, u.text("%"))
            },
            Kind::String,
        ))
    }

    fn set_activity(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut phase = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let remaining = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let duration = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let power = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))) as u32,
        ));

        let kept: Value;
        let now: Value;
        let copy: Value;
        let label: Value;
        let mut changed: Value;
        let native: Value;
        let shown: Value;
        if u.compare(
            slot,
            u.get(u.class("survarium.controls.QuickSlots")?, "TANK_CELL")?,
            Comparison::Greater,
        ) {
            return Ok(Flag(false));
        }
        let seconds = Number(f64::from(u.int(if u.equals(phase, Number(2.0)) {
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number((u.number(remaining)) / (1000.0))],
            )?
        } else {
            Number(0.0)
        }) as u32));
        let activation = Number(f64::from(u.int(
            if (u.equals(phase, Number(1.0)))
                && (u.compare(duration, Number(0.0), Comparison::Greater))
            {
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(100.0),
                        u.send(
                            u.class("Math")?,
                            "ceil",
                            &[Number(
                                ((100.0) * (u.number(remaining))) / (u.number(duration)),
                            )],
                        )?,
                    ],
                )?
            } else {
                Number(0.0)
            },
        ) as u32));
        let old = u.at(u.get(this, "_activities")?, slot)?;
        if (u.equals(
            phase,
            u.get(u.class("survarium.controls.QuickSlots")?, "ACTIVITY_WEAR")?,
        )) || (u.equals(
            phase,
            u.get(
                u.class("survarium.controls.QuickSlots")?,
                "ACTIVITY_WEAR_MASTER",
            )?,
        )) {
            kept = Number(u.number(
                if u.equals(
                    phase,
                    u.get(
                        u.class("survarium.controls.QuickSlots")?,
                        "ACTIVITY_WEAR_MASTER",
                    )?,
                ) {
                    Number(0.9)
                } else {
                    Number(0.8)
                },
            ));
            phase = Number(f64::from(
                u.int(u.get(u.class("survarium.controls.QuickSlots")?, "ACTIVITY_WEAR")?) as u32,
            ));
            now = Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?)));
            copy = Flag(u.truth({
                let test = {
                    let test = {
                        let test = old;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.get(old, "phase")?, phase))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(old, "id")?, duration))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(old, "kept")?, kept))
                }
            }));
            label = u.coerce(
                u.send(
                    u.class("survarium.controls.QuickSlots")?,
                    "powerLabel",
                    &[power],
                )?,
                Kind::String,
            );
            if (u.truth(copy)) && (u.equals(u.get(old, "uses")?, remaining)) {
                changed = Flag(!u.equals(u.get(old, "power")?, label));
                u.set(old, "power", label)?;
                if (u.truth(u.get(old, "previous")?)) && (u.get(old, "since")?.missing()) {
                    native = u.at(u.get(this, "_nativeSlots")?, slot)?;
                    if (u.truth(native))
                        && (u.compare(u.get(native, "cooldown")?, Number(0.0), Comparison::Greater))
                    {
                        u.set(old, "since", now)?;
                        changed = Flag(true);
                    }
                } else if (u.truth(u.get(old, "previous")?))
                    && (u.compare(
                        Number((u.number(now)) - (u.number(u.get(old, "since")?))),
                        u.get(u.class("survarium.controls.QuickSlots")?, "WEAR_SWITCH_MS")?,
                        Comparison::GreaterEqual,
                    ))
                {
                    u.set(old, "previous", Null)?;
                    changed = Flag(true);
                }
                if !(u.truth(changed)) {
                    return Ok(Flag(false));
                }
                return Ok(Flag(u.truth(
                    if u.truth(u.at(u.get(this, "_nativeSlots")?, slot)?) {
                        u.send(
                            this,
                            "renderSlot",
                            &[u.send(
                                this,
                                "presentation",
                                &[u.at(u.get(this, "_nativeSlots")?, slot)?],
                            )?],
                        )?
                    } else {
                        Flag(false)
                    },
                )));
            }
            shown = u.coerce(
                if u.truth(copy) {
                    if (u.truth(u.get(old, "previous")?)) && (u.get(old, "since")?.missing()) {
                        u.get(old, "previous")?
                    } else {
                        u.get(old, "power")?
                    }
                } else {
                    Null
                },
                Kind::String,
            );
            u.put(
                u.get(this, "_activities")?,
                slot,
                u.record(&[
                    ("phase", phase),
                    ("kept", kept),
                    ("uses", remaining),
                    ("power", label),
                    ("id", duration),
                    (
                        "previous",
                        if ((u.truth(copy))
                            && (u.compare(u.get(old, "uses")?, remaining, Comparison::Less)))
                            && (!u.equals(shown, label))
                        {
                            shown
                        } else {
                            Null
                        },
                    ),
                    ("since", Null),
                ]),
            )?;
            return Ok(Flag(u.truth(
                if u.truth(u.at(u.get(this, "_nativeSlots")?, slot)?) {
                    u.send(
                        this,
                        "renderSlot",
                        &[u.send(
                            this,
                            "presentation",
                            &[u.at(u.get(this, "_nativeSlots")?, slot)?],
                        )?],
                    )?
                } else {
                    Flag(false)
                },
            )));
        }
        if (((u.truth(old)) && (u.equals(u.get(old, "phase")?, phase)))
            && (u.equals(u.get(old, "seconds")?, seconds)))
            && (u.equals(u.get(old, "activation")?, activation))
        {
            return Ok(Flag(false));
        }
        u.put(
            u.get(this, "_activities")?,
            slot,
            u.record(&[
                ("phase", phase),
                ("seconds", seconds),
                ("activation", activation),
            ]),
        )?;
        Ok(Flag(u.truth(
            if u.truth(u.at(u.get(this, "_nativeSlots")?, slot)?) {
                u.send(
                    this,
                    "renderSlot",
                    &[u.send(
                        this,
                        "presentation",
                        &[u.at(u.get(this, "_nativeSlots")?, slot)?],
                    )?],
                )?
            } else {
                Flag(false)
            },
        )))
    }

    fn presentation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let native_slot = Value::arg(args, 0);

        let mut key: Value;

        let switching: Value;
        let result = u.record(&[]);
        {
            let iteration_values = native_slot;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(result, key, u.at(native_slot, key)?)?;
            }
        }
        let activity = u.at(
            u.get(this, "_activities")?,
            Number(f64::from(u.int(u.get(native_slot, "slot_id")?) as u32)),
        )?;
        if ((u.truth(activity))
            && (u.equals(
                u.get(activity, "phase")?,
                u.get(u.class("survarium.controls.QuickSlots")?, "ACTIVITY_WEAR")?,
            )))
            && (u.truth(u.get(native_slot, "is_artefact")?))
        {
            switching = Flag(u.truth({
                let test = u.get(activity, "previous")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(activity, "since")?.missing())
                }
            }));
            u.set(
                result,
                "wearPower",
                if (u.truth(u.get(activity, "previous")?)) && (!(u.truth(switching))) {
                    u.get(activity, "previous")?
                } else {
                    u.get(activity, "power")?
                },
            )?;
            u.set(
                result,
                "previousPower",
                if u.truth(switching) {
                    u.get(activity, "previous")?
                } else {
                    Null
                },
            )?;
        } else if ((u.truth(activity))
            && (u.equals(
                u.get(activity, "phase")?,
                u.get(
                    u.class("survarium.controls.QuickSlots")?,
                    "ACTIVITY_BOOSTED",
                )?,
            )))
            && (!(u.truth(u.get(native_slot, "is_artefact")?)))
            || (((u.truth(activity))
                && (u.equals(
                    u.get(activity, "phase")?,
                    u.get(
                        u.class("survarium.controls.QuickSlots")?,
                        "ACTIVITY_DISABLED",
                    )?,
                )))
                && (u.truth(u.get(native_slot, "is_artefact")?)))
        {
            u.set(result, "activityPhase", u.get(activity, "phase")?)?;
            u.set(result, "activitySeconds", Number(0.0))?;
        } else if (((u.truth(activity)) && (!u.equals(u.get(activity, "phase")?, Number(0.0))))
            && (!u.equals(
                u.get(activity, "phase")?,
                u.get(u.class("survarium.controls.QuickSlots")?, "ACTIVITY_WEAR")?,
            )))
            && (!(u.truth(u.get(native_slot, "is_artefact")?)))
        {
            u.set(result, "enabled", Flag(true))?;
            u.set(result, "activityPhase", u.get(activity, "phase")?)?;
            u.set(result, "activitySeconds", u.get(activity, "seconds")?)?;
            u.set(
                result,
                "cooldown",
                if u.equals(u.get(activity, "phase")?, Number(1.0)) {
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[Number(1.0), u.get(activity, "activation")?],
                    )?
                } else {
                    Number(0.0)
                },
            )?;
        } else {
            u.set(result, "activityPhase", Number(0.0))?;
            u.set(result, "activitySeconds", Number(0.0))?;
        }
        Ok(result)
    }

    fn register_icon_container(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let link = Value::arg(args, 0);

        let mut bitmap: Value;
        u.set(this, "_iconContainer", link)?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.controls.QuickSlots")?,
                &["SRP_HUD_ICONS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            bitmap = u.get(
                u.at(
                    u.get(u.class("survarium.controls.QuickSlots")?, "SRP_HUD_ICONS")?,
                    i,
                )?,
                "bitmap",
            )?;
            u.send(
                link,
                "setIcon",
                &[
                    u.plus(
                        u.get(u.class("survarium.controls.QuickSlots")?, "SRP_FIRST_CELL")?,
                        i,
                    ),
                    u.construct(bitmap, &[])?,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_gray_icons(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        {
            let iteration_values = value;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                _ = key_of;
            }
        }
        u.set(this, "_grayBitmaps", value)?;
        Ok(Undefined)
    }

    fn fill_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_p = Value::arg(args, 0);
        u.put(
            u.get(this, "_nativeSlots")?,
            Number(f64::from(u.int(u.get(v_p, "slot_id")?) as u32)),
            v_p,
        )?;
        Ok(Flag(u.truth(u.send(
            this,
            "renderSlot",
            &[u.send(this, "presentation", &[v_p])?],
        )?)))
    }

    fn render_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_p = Value::arg(args, 0);

        let origin: Value;
        let data: Value;
        let len = Number(f64::from(
            u.int(u.path(this, &["_slots_items", "length"])?) as u32
        ));
        let mut found = Flag(false);
        let mut i = Number(0.0);
        while u.compare(i, len, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_slots_items")?, i)?, "slot_id")?,
                u.get(v_p, "slot_id")?,
            ) {
                found = Flag(true);
                if !(u.truth(u.get(v_p, "enabled")?)) {
                    u.send(u.get(this, "_slots_items")?, "splice", &[i, Number(1.0)])?;
                } else {
                    origin = u.at(u.get(this, "_slots_items")?, i)?;
                    if ((((((((((u.equals(u.get(v_p, "icon")?, u.get(origin, "icon_id")?))
                        && (u.equals(u.get(v_p, "count")?, u.get(origin, "count")?)))
                        && (u.equals(
                            u.get(v_p, "is_artefact")?,
                            u.get(origin, "is_artefact")?,
                        )))
                        && (u.equals(u.get(v_p, "timer")?, u.get(origin, "timer")?)))
                        && (u.equals(u.get(v_p, "cooldown")?, u.get(origin, "cooldown")?)))
                        && (u.equals(u.get(v_p, "enabled")?, u.get(origin, "enabled")?)))
                        && (u.equals(u.get(v_p, "hotkey")?, u.get(origin, "hotkey")?)))
                        && (u.equals(
                            u.get(v_p, "activityPhase")?,
                            u.get(origin, "activityPhase")?,
                        )))
                        && (u.equals(
                            u.get(v_p, "activitySeconds")?,
                            u.get(origin, "activitySeconds")?,
                        )))
                        && (u.equals(u.get(v_p, "wearPower")?, u.get(origin, "wearPower")?)))
                        && (u.equals(
                            u.get(v_p, "previousPower")?,
                            u.get(origin, "previousPower")?,
                        ))
                    {
                        return Ok(Flag(false));
                    }
                    u.put(
                        u.get(this, "_slots_items")?,
                        i,
                        u.send(this, "create_object", &[v_p, origin])?,
                    )?;
                }
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if !(u.truth(found)) {
            if u.truth(u.get(v_p, "enabled")?) {
                data = u.send(this, "create_object", &[v_p, Null])?;
                i = Number(0.0);
                while u.compare(i, len, Comparison::LessEqual) {
                    u.iteration()?;
                    if u.equals(i, len) {
                        u.send(u.get(this, "_slots_items")?, "push", &[data])?;
                        break;
                    } else if u.compare(
                        u.get(u.at(u.get(this, "_slots_items")?, i)?, "slot_id")?,
                        u.get(v_p, "slot_id")?,
                        Comparison::Greater,
                    ) {
                        u.send(
                            u.get(this, "_slots_items")?,
                            "splice",
                            &[i, Number(0.0), data],
                        )?;
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            } else {
                return Ok(Flag(false));
            }
        }
        u.set(
            u.get(this, "slots_list")?,
            "visible",
            Flag(u.compare(
                u.path(this, &["_slots_items", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )),
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_slots_items")?],
            )?,
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "width",
            if u.truth(u.path(this, &["_slots_items", "length"])?) {
                u.plus(
                    Number(
                        (u.number(u.path(this, &["_slots_items", "length"])?))
                            * (u.number(u.path(this, &["slots_list", "columnWidth"])?)),
                    ),
                    Number(8.0),
                )
            } else {
                Number(10.0)
            },
        )?;
        Ok(Flag(
            !u.equals(u.path(this, &["_slots_items", "length"])?, len),
        ))
    }

    fn cell_bounds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let renderer: Value;
        let ground: Value;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_slots_items", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_slots_items")?, i)?, "slot_id")?,
                slot,
            ) {
                renderer = u.cast(
                    u.send(u.get(this, "slots_list")?, "getRendererAt", &[i])?,
                    u.class("DisplayObject")?,
                );
                if renderer.missing() {
                    return Ok(Null);
                }
                ground = u.cast(u.get(renderer, "background")?, u.class("DisplayObject")?);
                return u.send(
                    if !ground.missing() { ground } else { renderer },
                    "getBounds",
                    &[this],
                );
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Null)
    }

    fn clean(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "_slots_items")?, "length", Number(0.0))?;
        u.set(this, "_nativeSlots", u.list(&[]))?;
        u.set(this, "_activities", u.list(&[]))?;
        u.set(
            u.get(this, "slots_list")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[u.list(&[])])?,
        )?;
        u.set(u.get(this, "slots_list")?, "width", Number(10.0))?;
        u.set(u.get(this, "slots_list")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn fill_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Value::arg(args, 0);

        let mut current_item_descr: Value;
        let mut icon_row: Value;
        let mut icon_column: Value;
        let mut icon_id: Value;
        let mut icon_index: Value;
        let mut icon: Value;
        let mut gray_icon: Value;
        u.set(this, "_nativeSlots", u.list(&[]))?;
        u.set(this, "_activities", u.list(&[]))?;
        u.set(u.get(this, "_slots_items")?, "length", Number(0.0))?;
        let converted_items = u.construct(u.class("Array")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(p, "length")?, Comparison::Less) {
            u.iteration()?;
            current_item_descr = u.at(p, i)?;
            u.put(
                u.get(this, "_nativeSlots")?,
                Number(f64::from(
                    u.int(u.get(current_item_descr, "slot_id")?) as u32
                )),
                current_item_descr,
            )?;
            if u.get(current_item_descr, "icon_row")?.missing() {
                u.set(
                    current_item_descr,
                    "icon_row",
                    u.plus(
                        Number(
                            (u.number(u.get(current_item_descr, "icon")?))
                                % (u.number(u.get(this, "otherRows")?)),
                        ),
                        Number(1.0),
                    ),
                )?;
                u.set(
                    current_item_descr,
                    "icon_column",
                    u.plus(
                        Number(f64::from(u.int(Number(
                            (u.number(u.get(current_item_descr, "icon")?))
                                / (u.number(u.get(this, "otherRows")?)),
                        )))),
                        Number(1.0),
                    ),
                )?;
            }
            icon_row = Number(f64::from(u.int(Number(
                (u.number(u.get(current_item_descr, "icon_row")?)) - (1.0),
            ))));
            icon_column = Number(f64::from(u.int(Number(
                (u.number(u.get(current_item_descr, "icon_column")?)) - (1.0),
            ))));
            icon_id = Number(f64::from(u.int(u.plus(
                Number((u.number(icon_column)) * (u.number(u.get(this, "otherRows")?))),
                icon_row,
            ))));
            u.set(current_item_descr, "icon", icon_id)?;
            icon_index = Number(f64::from(u.int(u.send(
                u.get(this, "hudIcons")?,
                "indexOf",
                &[u.get(current_item_descr, "icon")?],
            )?)));
            icon = u.send(u.get(this, "_iconContainer")?, "getIcon", &[icon_index])?;
            gray_icon = Null;
            if u.truth(u.at(u.get(this, "_grayBitmaps")?, icon_index)?) {
                gray_icon = u.send(
                    u.cast(
                        u.at(u.get(this, "_grayBitmaps")?, icon_index)?,
                        u.class("survarium.core.Icon")?,
                    ),
                    "clone",
                    &[],
                )?;
            }
            if u.truth(u.get(current_item_descr, "enabled")?) {
                u.send(
                    converted_items,
                    "push",
                    &[u.record(&[
                        ("id", u.get(current_item_descr, "id")?),
                        ("slot_id", u.get(current_item_descr, "slot_id")?),
                        ("dictId", u.get(current_item_descr, "dictId")?),
                        ("name", u.get(current_item_descr, "name")?),
                        ("icon", icon),
                        ("coloredIcon", icon),
                        ("grayIcon", gray_icon),
                        ("icon_id", u.get(current_item_descr, "icon")?),
                        ("count", u.get(current_item_descr, "count")?),
                        ("cooldown", u.get(current_item_descr, "cooldown")?),
                        ("enabled", u.get(current_item_descr, "enabled")?),
                        ("hotkey", u.get(current_item_descr, "hotkey")?),
                        ("timer", u.get(current_item_descr, "timer")?),
                        ("is_artefact", u.get(current_item_descr, "is_artefact")?),
                    ])],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(this, "_slots_items", converted_items)?;
        u.set(
            u.get(this, "slots_list")?,
            "width",
            if u.truth(u.path(this, &["_slots_items", "length"])?) {
                u.plus(
                    Number(
                        (u.number(u.path(this, &["_slots_items", "length"])?))
                            * (u.number(u.path(this, &["slots_list", "columnWidth"])?)),
                    ),
                    Number(8.0),
                )
            } else {
                Number(10.0)
            },
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "visible",
            Flag(u.compare(
                u.path(this, &["_slots_items", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )),
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[converted_items],
            )?,
        )?;
        u.send(
            u.at(u.get(this, "parent")?, u.text("layout"))?,
            "reflow",
            &[],
        )?;
        Ok(Undefined)
    }

    fn create_object(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let current_value = Value::arg(args, 1);

        let icon_row = Number(f64::from(
            u.int(Number((u.number(u.get(value, "icon_row")?)) - (1.0))),
        ));
        let icon_column = Number(f64::from(
            u.int(Number((u.number(u.get(value, "icon_column")?)) - (1.0))),
        ));
        let icon_id = Number(f64::from(u.int(u.plus(
            Number((u.number(icon_column)) * (u.number(u.get(this, "otherRows")?))),
            icon_row,
        ))));
        u.set(value, "icon", icon_id)?;
        let is_same = Flag(u.truth({
            let test = current_value;
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(value, "icon")?, u.get(current_value, "icon_id")?))
            }
        }));
        let icon_index = Number(f64::from(u.int(u.send(
            u.get(this, "hudIcons")?,
            "indexOf",
            &[u.get(value, "icon")?],
        )?)));
        let icon = if u.truth(is_same) {
            u.get(current_value, "coloredIcon")?
        } else {
            u.send(u.get(this, "_iconContainer")?, "getIcon", &[icon_index])?
        };
        let mut gray_icon = Null;
        if u.truth(u.at(u.get(this, "_grayBitmaps")?, icon_index)?) {
            gray_icon = if u.truth(is_same) {
                u.get(current_value, "grayIcon")?
            } else {
                u.send(
                    u.cast(
                        u.at(u.get(this, "_grayBitmaps")?, icon_index)?,
                        u.class("survarium.core.Icon")?,
                    ),
                    "clone",
                    &[],
                )?
            };
        }
        let disabled = Flag(u.truth({
            let test = Flag(u.equals(
                u.get(value, "activityPhase")?,
                u.get(
                    u.class("survarium.controls.QuickSlots")?,
                    "ACTIVITY_DISABLED",
                )?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!gray_icon.missing())
            }
        }));
        Ok(u.record(&[
            ("id", u.get(value, "id")?),
            ("slot_id", u.get(value, "slot_id")?),
            ("icon", if u.truth(disabled) { gray_icon } else { icon }),
            ("coloredIcon", icon),
            ("grayIcon", gray_icon),
            ("icon_id", u.get(value, "icon")?),
            ("count", u.get(value, "count")?),
            ("cooldown", u.get(value, "cooldown")?),
            ("enabled", u.get(value, "enabled")?),
            ("hotkey", u.get(value, "hotkey")?),
            ("timer", u.get(value, "timer")?),
            ("activityPhase", u.get(value, "activityPhase")?),
            ("activitySeconds", u.get(value, "activitySeconds")?),
            ("wearPower", u.get(value, "wearPower")?),
            ("previousPower", u.get(value, "previousPower")?),
            ("is_artefact", u.get(value, "is_artefact")?),
        ]))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TANK_CELL", Number(6.0))?;
        u.set(this, "ACTIVITY_INTERRUPTED", Number(3.0))?;
        u.set(this, "ACTIVITY_BOOSTED", Number(4.0))?;
        u.set(this, "ACTIVITY_WEAR", Number(5.0))?;
        u.set(this, "ACTIVITY_WEAR_MASTER", Number(6.0))?;
        u.set(this, "ACTIVITY_DISABLED", Number(7.0))?;
        u.set(this, "WEAR_SWITCH_MS", Number(1200.0))?;
        u.set(
            this,
            "NATIVE_HUD_ICONS",
            u.list(&[
                Number(17.0),
                Number(18.0),
                Number(19.0),
                Number(20.0),
                Number(21.0),
                Number(22.0),
                Number(13.0),
                Number(42.0),
                Number(67.0),
                Number(74.0),
                Number(14.0),
                Number(15.0),
                Number(9.0),
                Number(23.0),
                Number(12.0),
                Number(49.0),
                Number(50.0),
                Number(16.0),
                Number(10.0),
                Number(11.0),
                Number(51.0),
                Number(52.0),
                Number(53.0),
                Number(-1.0),
                Number(-1.0),
                Number(-1.0),
                Number(-1.0),
                Number(-1.0),
                Number(110.0),
                Number(113.0),
            ]),
        )?;
        u.set(
            this,
            "SRP_HUD_ICONS",
            u.list(&[
                u.record(&[
                    ("icon", Number(302.0)),
                    ("bitmap", u.class("HudItemDoubleCylinder")?),
                ]),
                u.record(&[
                    ("icon", Number(59.0)),
                    ("bitmap", u.class("HudItemMilitaryMedkit")?),
                ]),
                u.record(&[
                    ("icon", Number(60.0)),
                    ("bitmap", u.class("HudItemBlackMarketMedkit")?),
                ]),
                u.record(&[
                    ("icon", Number(61.0)),
                    ("bitmap", u.class("HudItemScienceMedkit")?),
                ]),
            ]),
        )?;
        u.set(
            this,
            "SRP_FIRST_CELL",
            u.path(this, &["NATIVE_HUD_ICONS", "length"])?,
        )?;
        Ok(Undefined)
    }

    fn build_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let entry = Value::arg(args, 0);
        Ok(Number(f64::from(u.int(u.get(entry, "icon")?))))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        u.set(this, "_slots_items", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_nativeSlots", u.list(&[]))?;
        u.set(this, "_activities", u.list(&[]))?;
        u.set(
            this,
            "_grayBitmaps",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "otherRows", Number(22.0))?;
        u.set(
            this,
            "hudIcons",
            u.send(
                u.get(
                    u.class("survarium.controls.QuickSlots")?,
                    "NATIVE_HUD_ICONS",
                )?,
                "concat",
                &[u.send(
                    u.get(u.class("survarium.controls.QuickSlots")?, "SRP_HUD_ICONS")?,
                    "map",
                    &[u.bind(scope, build_callback)],
                )?],
            )?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        Ok(Undefined)
    }
}

pub mod research_countdown_layout {
    use super::*;
    pub const RESEARCH_COUNTDOWN_LAYOUT: Panel = Panel {
        name: "survarium.controls.ResearchCountdownLayout",
        base: "Object",
        interfaces: &[],
        shared: &[Method("save", save), Method("style", style)],
        instance: &[
            Field("respawn", Kind::Reference),
            Field("_pregame", Kind::Reference),
            Field("_texts", Kind::Reference),
            Field("_respawnText", Kind::Reference),
            Field("_respawnVisible", Kind::Boolean),
            Field("_pregamePosition", Kind::Reference),
            Field("_alignH", Kind::String),
            Field("_alignV", Kind::String),
            Method("place", place),
            Method("restore", restore),
        ],
        start: None,
        create: Some(build),
    };

    fn save(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        Ok(u.record(&[
            ("field", field),
            ("format", u.get(field, "defaultTextFormat")?),
            ("filters", u.get(field, "filters")?),
            ("autoSize", u.get(field, "autoSize")?),
            ("wrap", u.get(field, "wordWrap")?),
            ("x", u.get(field, "x")?),
            ("y", u.get(field, "y")?),
            ("width", u.get(field, "width")?),
            ("height", u.get(field, "height")?),
        ]))
    }

    fn style(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);

        let format = u.get(field, "defaultTextFormat")?;
        u.set(format, "size", Number(18.0))?;
        u.set(format, "color", Number(16777215.0))?;
        u.set(format, "align", u.text("center"))?;
        u.set(field, "defaultTextFormat", format)?;
        u.send(field, "setTextFormat", &[format])?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "CENTER")?,
        )?;
        u.set(
            field,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    Number(0.0),
                    Number(0.9),
                    Number(3.0),
                    Number(3.0),
                    Number(3.0),
                ],
            )?]),
        )?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let units = Value::arg(args, 0);

        let hud = u.get(units, "parent")?;
        if (hud.missing()) || (u.path(this, &["respawn", "parent"])?.missing()) {
            return Ok(Undefined);
        }
        if u.truth(u.path(this, &["respawn", "visible"])?) {
            u.set(u.get(this, "respawn")?, "visible", Flag(false))?;
        }
        let text = u.coerce(
            if u.path(this, &["respawn", "text"])?.missing() {
                u.text("")
            } else {
                u.path(this, &["respawn", "text"])?
            },
            Kind::String,
        );
        if !u.equals(u.path(this, &["_respawnText", "text"])?, text) {
            u.set(u.get(this, "_respawnText")?, "text", text)?;
        }
        if !u.equals(
            u.path(this, &["_respawnText", "visible"])?,
            Flag(u.compare(u.get(text, "length")?, Number(0.0), Comparison::Greater)),
        ) {
            u.set(
                u.get(this, "_respawnText")?,
                "visible",
                Flag(u.compare(u.get(text, "length")?, Number(0.0), Comparison::Greater)),
            )?;
        }
        let context = u.path(this, &["_pregame", "contextText"])?;
        if (!u.equals(
            u.get(context, "autoSize")?,
            u.get(u.class("TextFieldAutoSize")?, "CENTER")?,
        )) || (u.truth(u.get(context, "wordWrap")?))
        {
            u.send(
                u.class("survarium.controls.ResearchCountdownLayout")?,
                "style",
                &[context],
            )?;
        }
        let mut bottom = Number(u.number(u.plus(
            u.get(
                u.send(
                    hud,
                    "globalToLocal",
                    &[u.send(
                        units,
                        "localToGlobal",
                        &[u.construct(
                            u.class("Point")?,
                            &[Number(0.0), u.get(units, "contentBottom")?],
                        )?],
                    )?],
                )?,
                "y",
            )?,
            Number(4.0),
        )));
        let bounds = u.send(context, "getBounds", &[u.get(this, "_pregame")?])?;
        let mut x = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                ((u.number(u.get(units, "x")?)) - (u.number(u.get(bounds, "x")?)))
                    - ((u.number(u.get(bounds, "width")?)) / (2.0)),
            )],
        )?));
        if !u.equals(u.path(this, &["_pregame", "x"])?, x) {
            u.set(u.get(this, "_pregame")?, "x", x)?;
        }
        let mut y = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(bottom)) - (u.number(u.get(bounds, "y")?)))],
        )?));
        if !u.equals(u.path(this, &["_pregame", "y"])?, y) {
            u.set(u.get(this, "_pregame")?, "y", y)?;
        }
        if (u.truth(u.path(this, &["_pregame", "visible"])?))
            && (u.compare(u.get(context, "length")?, Number(0.0), Comparison::Greater))
        {
            bottom =
                Number(u.number(u.plus(bottom, u.plus(u.get(bounds, "height")?, Number(6.0)))));
        }
        let anchor = u.send(
            u.path(this, &["respawn", "parent"])?,
            "globalToLocal",
            &[u.send(
                hud,
                "localToGlobal",
                &[u.construct(u.class("Point")?, &[u.get(units, "x")?, bottom])?],
            )?],
        )?;
        x = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.get(anchor, "x")?))
                    - ((u.number(u.path(this, &["_respawnText", "width"])?)) / (2.0)),
            )],
        )?));
        if !u.equals(u.path(this, &["_respawnText", "x"])?, x) {
            u.set(u.get(this, "_respawnText")?, "x", x)?;
        }
        y = Number(u.number(u.send(u.class("Math")?, "round", &[u.get(anchor, "y")?])?));
        if !u.equals(u.path(this, &["_respawnText", "y"])?, y) {
            u.set(u.get(this, "_respawnText")?, "y", y)?;
        }
        Ok(Undefined)
    }

    fn restore(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut saved: Value;
        let mut field: Value;
        {
            let iteration_values = u.get(this, "_texts")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                saved = u.at(iteration_values, key_of)?;
                field = u.get(saved, "field")?;
                u.set(
                    field,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "NONE")?,
                )?;
                u.set(field, "wordWrap", u.get(saved, "wrap")?)?;
                u.set(field, "defaultTextFormat", u.get(saved, "format")?)?;
                u.send(field, "setTextFormat", &[u.get(saved, "format")?])?;
                u.set(field, "filters", u.get(saved, "filters")?)?;
                u.set(field, "width", u.get(saved, "width")?)?;
                u.set(field, "height", u.get(saved, "height")?)?;
                u.set(field, "x", u.get(saved, "x")?)?;
                u.set(field, "y", u.get(saved, "y")?)?;
                u.set(field, "autoSize", u.get(saved, "autoSize")?)?;
            }
        }
        if !u.path(this, &["_respawnText", "parent"])?.missing() {
            u.send(
                u.path(this, &["_respawnText", "parent"])?,
                "removeChild",
                &[u.get(this, "_respawnText")?],
            )?;
        }
        u.set(
            u.get(this, "respawn")?,
            "visible",
            u.get(this, "_respawnVisible")?,
        )?;
        u.set(
            u.get(this, "_pregame")?,
            "x",
            u.path(this, &["_pregamePosition", "x"])?,
        )?;
        u.set(
            u.get(this, "_pregame")?,
            "y",
            u.path(this, &["_pregamePosition", "y"])?,
        )?;
        u.set(
            u.path(this, &["_pregame", "layoutData"])?,
            "alignH",
            u.get(this, "_alignH")?,
        )?;
        u.set(
            u.path(this, &["_pregame", "layoutData"])?,
            "alignV",
            u.get(this, "_alignV")?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let respawn = Value::arg(args, 0);
        let pregame = Value::arg(args, 1);
        u.base_init(this, "Object", &[])?;
        u.set(this, "respawn", respawn)?;
        u.set(this, "_pregame", pregame)?;
        u.send(respawn, "validateNow", &[])?;
        u.set(
            this,
            "_texts",
            u.list(&[u.send(
                u.class("survarium.controls.ResearchCountdownLayout")?,
                "save",
                &[u.get(pregame, "contextText")?],
            )?]),
        )?;
        u.set(this, "_respawnVisible", u.get(respawn, "visible")?)?;
        u.set(
            this,
            "_respawnText",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(
            u.get(this, "_respawnText")?,
            "defaultTextFormat",
            u.path(respawn, &["textField", "defaultTextFormat"])?,
        )?;
        u.set(
            u.get(this, "_respawnText")?,
            "embedFonts",
            u.path(respawn, &["textField", "embedFonts"])?,
        )?;
        u.set(u.get(this, "_respawnText")?, "selectable", Flag(false))?;
        u.set(u.get(this, "_respawnText")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "_respawnText")?, "multiline", Flag(false))?;
        u.send(
            u.class("survarium.controls.ResearchCountdownLayout")?,
            "style",
            &[u.get(this, "_respawnText")?],
        )?;
        u.set(u.get(this, "_respawnText")?, "visible", Flag(false))?;
        u.send(
            u.get(respawn, "parent")?,
            "addChild",
            &[u.get(this, "_respawnText")?],
        )?;
        u.set(respawn, "visible", Flag(false))?;
        u.set(
            this,
            "_pregamePosition",
            u.construct(
                u.class("Point")?,
                &[u.get(pregame, "x")?, u.get(pregame, "y")?],
            )?,
        )?;
        u.set(this, "_alignH", u.path(pregame, &["layoutData", "alignH"])?)?;
        u.set(this, "_alignV", u.path(pregame, &["layoutData", "alignV"])?)?;
        u.set(
            u.get(pregame, "layoutData")?,
            "alignH",
            u.set(u.get(pregame, "layoutData")?, "alignV", u.text("none"))?,
        )?;
        u.send(
            u.class("survarium.controls.ResearchCountdownLayout")?,
            "style",
            &[u.get(pregame, "contextText")?],
        )?;
        Ok(Undefined)
    }
}

pub mod research_minimap_point {
    use super::*;
    pub const RESEARCH_MINIMAP_POINT: Panel = Panel {
        name: "survarium.controls.ResearchMinimapPoint",
        base: "survarium.controls.MinimapObjectBasix",
        interfaces: &[],
        shared: &[Field("RADIUS", Kind::Number)],
        instance: &[Method("setState", set_state)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cp_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let owner0 = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let capturing = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let progress = Number(u.number(Value::arg(args, 3)));
        let own_team = Number(f64::from(u.int(Value::arg(args, 4)) as u32));

        let g = u.get(this, "graphics")?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.5)])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(
                    u.get(
                        u.class("survarium.controls.ResearchMinimapPoint")?,
                        "RADIUS",
                    )?,
                    Number(2.0),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.send(
                    u.class("survarium.controls.ResearchUnits")?,
                    "colourOf",
                    &[owner0, own_team],
                )?,
                Number(0.95),
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.get(
                    u.class("survarium.controls.ResearchMinimapPoint")?,
                    "RADIUS",
                )?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        if ((!u.equals(capturing, Number(2.0)))
            && (u.compare(progress, Number(0.0), Comparison::Greater)))
            && (!((u.equals(owner0, capturing))
                && (u.compare(progress, Number(100.0), Comparison::GreaterEqual))))
        {
            u.send(
                u.class("survarium.controls.ResearchUnits")?,
                "drawRing",
                &[
                    g,
                    u.get(
                        u.class("survarium.controls.ResearchMinimapPoint")?,
                        "RADIUS",
                    )?,
                    Number(2.0),
                    Number((u.number(progress)) / (100.0)),
                    u.send(
                        u.class("survarium.controls.ResearchUnits")?,
                        "colourOf",
                        &[capturing, own_team],
                    )?,
                ],
            )?;
        }
        u.send(
            u.class("survarium.controls.ResearchUnits")?,
            "drawLetter",
            &[
                g,
                cp_id,
                Number(
                    (u.number(u.get(
                        u.class("survarium.controls.ResearchMinimapPoint")?,
                        "RADIUS",
                    )?)) * (1.1),
                ),
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RADIUS", Number(7.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.MinimapObjectBasix", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod research_units {
    use super::*;
    pub const RESEARCH_UNITS: Panel = Panel {
        name: "survarium.controls.ResearchUnits",
        base: "survarium.controls.TopRow",
        interfaces: &[],
        shared: &[
            Field("OWN", Kind::Uint),
            Field("ENEMY", Kind::Uint),
            Field("NOBODY", Kind::Uint),
            Field("NO_TEAM", Kind::Uint),
            Field("RADIUS", Kind::Number),
            Field("RING", Kind::Number),
            Field("SPACING", Kind::Number),
            Field("INSIDE", Kind::Number),
            Field("TOP", Kind::Number),
            Field("TIMER_SIZE", Kind::Number),
            Method("colourOf", colour_of),
            Method("drawLetter", draw_letter),
            Method("drawRing", draw_ring),
            Method("timeText", time_text),
        ],
        instance: &[
            Field("_units", Kind::Reference),
            Field("_alerts", Kind::Reference),
            Field("_timers", Kind::Reference),
            Read("contentBottom", get_content_bottom),
            Method("makeTimer", make_timer),
            Method("update", update),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_content_bottom(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut timer: Value;
        let mut bottom = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_units", "length"])?, Comparison::Less) {
            u.iteration()?;
            bottom = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    bottom,
                    Number(
                        (u.number(u.plus(
                            u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                            u.get(u.class("survarium.controls.ResearchUnits")?, "RING")?,
                        ))) * (u.number(u.get(u.at(u.get(this, "_units")?, i)?, "scaleY")?)),
                    ),
                ],
            )?));
            timer = u.at(u.get(this, "_timers")?, i)?;
            if u.truth(u.get(timer, "visible")?) {
                bottom = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[bottom, u.plus(u.get(timer, "y")?, u.get(timer, "height")?)],
                )?));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(u.number(bottom)))
    }

    fn colour_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let own_team = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.equals(team, u.get(this, "NO_TEAM")?) {
            return Ok(Number(f64::from(u.int(u.get(this, "NOBODY")?) as u32)));
        }
        Ok(Number(f64::from(u.int(if u.equals(team, own_team) {
            u.get(this, "OWN")?
        } else {
            u.get(this, "ENEMY")?
        }) as u32)))
    }

    fn draw_letter(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let cp_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let size = Number(u.number(Value::arg(args, 2)));

        let h = Number(u.number(size));
        let w = Number((u.number(size)) * (0.7));
        u.send(
            g,
            "lineStyle",
            &[Number(2.0), Number(16777215.0), Number(1.0)],
        )?;
        if u.equals(cp_id, Number(0.0)) {
            u.send(
                g,
                "moveTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((u.number(h)) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[Number(0.0), Number((-(u.number(h))) / (2.0))],
            )?;
            u.send(
                g,
                "lineTo",
                &[Number((u.number(w)) / (2.0)), Number((u.number(h)) / (2.0))],
            )?;
            u.send(
                g,
                "moveTo",
                &[
                    Number((-(u.number(w))) / (4.0)),
                    Number((u.number(h)) / (8.0)),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[Number((u.number(w)) / (4.0)), Number((u.number(h)) / (8.0))],
            )?;
        } else if u.equals(cp_id, Number(1.0)) {
            u.send(
                g,
                "moveTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((u.number(h)) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((-(u.number(h))) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[
                    Number((u.number(w)) / (6.0)),
                    Number((-(u.number(h))) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (2.0)),
                    Number((-(u.number(h))) / (2.0)),
                    Number((u.number(w)) / (2.0)),
                    Number((-(u.number(h))) / (4.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (2.0)),
                    Number(0.0),
                    Number((u.number(w)) / (6.0)),
                    Number(0.0),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[Number((-(u.number(w))) / (2.0)), Number(0.0)],
            )?;
            u.send(g, "moveTo", &[Number((u.number(w)) / (6.0)), Number(0.0)])?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (2.0)),
                    Number(0.0),
                    Number((u.number(w)) / (2.0)),
                    Number((u.number(h)) / (4.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (2.0)),
                    Number((u.number(h)) / (2.0)),
                    Number((u.number(w)) / (6.0)),
                    Number((u.number(h)) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "lineTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((u.number(h)) / (2.0)),
                ],
            )?;
        } else {
            u.send(
                g,
                "moveTo",
                &[
                    Number((u.number(w)) / (2.0)),
                    Number((-(u.number(h))) / (3.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (3.0)),
                    Number((-(u.number(h))) / (2.0)),
                    Number(0.0),
                    Number((-(u.number(h))) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((-(u.number(h))) / (2.0)),
                    Number((-(u.number(w))) / (2.0)),
                    Number(0.0),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((-(u.number(w))) / (2.0)),
                    Number((u.number(h)) / (2.0)),
                    Number(0.0),
                    Number((u.number(h)) / (2.0)),
                ],
            )?;
            u.send(
                g,
                "curveTo",
                &[
                    Number((u.number(w)) / (3.0)),
                    Number((u.number(h)) / (2.0)),
                    Number((u.number(w)) / (2.0)),
                    Number((u.number(h)) / (3.0)),
                ],
            )?;
        }
        u.send(g, "lineStyle", &[])?;
        Ok(Undefined)
    }

    fn draw_ring(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let radius = Number(u.number(Value::arg(args, 1)));
        let width = Number(u.number(Value::arg(args, 2)));
        let part = Number(u.number(Value::arg(args, 3)));
        let colour = Number(f64::from(u.int(Value::arg(args, 4)) as u32));

        let mut a: Value;
        let steps = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(part)) * (48.0))],
                )?,
            ],
        )?)));
        let mut i = Number(0.0);
        if u.compare(part, Number(0.0), Comparison::LessEqual) {
            return Ok(Undefined);
        }
        u.send(g, "beginFill", &[colour, Number(1.0)])?;

        while u.compare(i, steps, Comparison::LessEqual) {
            u.iteration()?;
            a = Number(u.number(u.plus(
                Number((-(u.number(u.get(u.class("Math")?, "PI")?))) / (2.0)),
                Number(
                    ((((2.0) * (u.number(u.get(u.class("Math")?, "PI")?))) * (u.number(part)))
                        * (u.number(i)))
                        / (u.number(steps)),
                ),
            )));
            if u.equals(i, Number(0.0)) {
                u.send(
                    g,
                    "moveTo",
                    &[
                        Number(
                            (u.number(u.send(u.class("Math")?, "cos", &[a])?))
                                * (u.number(u.plus(radius, width))),
                        ),
                        Number(
                            (u.number(u.send(u.class("Math")?, "sin", &[a])?))
                                * (u.number(u.plus(radius, width))),
                        ),
                    ],
                )?;
            } else {
                u.send(
                    g,
                    "lineTo",
                    &[
                        Number(
                            (u.number(u.send(u.class("Math")?, "cos", &[a])?))
                                * (u.number(u.plus(radius, width))),
                        ),
                        Number(
                            (u.number(u.send(u.class("Math")?, "sin", &[a])?))
                                * (u.number(u.plus(radius, width))),
                        ),
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(f64::from(u.int(steps)));

        while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            a = Number(u.number(u.plus(
                Number((-(u.number(u.get(u.class("Math")?, "PI")?))) / (2.0)),
                Number(
                    ((((2.0) * (u.number(u.get(u.class("Math")?, "PI")?))) * (u.number(part)))
                        * (u.number(i)))
                        / (u.number(steps)),
                ),
            )));
            u.send(
                g,
                "lineTo",
                &[
                    Number((u.number(u.send(u.class("Math")?, "cos", &[a])?)) * (u.number(radius))),
                    Number((u.number(u.send(u.class("Math")?, "sin", &[a])?)) * (u.number(radius))),
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn time_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let ms = Number(u.number(Value::arg(args, 0)));

        let mut seconds = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number((u.number(ms)) / (1000.0))],
        )?)));
        let minutes = Number(f64::from(u.int(Number(f64::from(
            u.int(Number((u.number(seconds)) / (60.0))),
        )))));
        seconds = Number(f64::from(u.int(Number((u.number(seconds)) % (60.0)))));
        Ok(u.coerce(
            u.add(&[
                minutes,
                u.text(":"),
                if u.compare(seconds, Number(10.0), Comparison::Less) {
                    u.text("0")
                } else {
                    u.text("")
                },
                seconds,
            ]),
            Kind::String,
        ))
    }

    fn make_timer(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
        let format = if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        let timer = u.construct(u.class("TextField")?, &[])?;
        u.set(
            format,
            "size",
            u.get(u.class("survarium.controls.ResearchUnits")?, "TIMER_SIZE")?,
        )?;
        u.set(format, "color", Number(16777215.0))?;
        u.set(timer, "defaultTextFormat", format)?;
        u.set(timer, "embedFonts", Flag(true))?;
        u.set(timer, "selectable", Flag(false))?;
        u.set(timer, "mouseEnabled", Flag(false))?;
        u.set(timer, "multiline", Flag(false))?;
        u.set(timer, "wordWrap", Flag(false))?;
        u.set(
            timer,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "CENTER")?,
        )?;
        u.set(
            timer,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    Number(0.0),
                    Number(0.9),
                    Number(3.0),
                    Number(3.0),
                    Number(3.0),
                ],
            )?]),
        )?;
        u.set(timer, "visible", Flag(false))?;
        Ok(timer)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let units = Value::arg(args, 0);
        let own_team = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut unit: Value;
        let mut shape: Value;
        let mut g: Value;
        let mut timer: Value;
        let mut alert: Value;
        let mut contested: Value;
        let mut advancing: Value;
        let mut i = Number(0.0);

        while u.compare(
            u.path(this, &["_units", "length"])?,
            u.get(units, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            shape = u.construct(u.class("Sprite")?, &[])?;
            u.send(this, "addChild", &[shape])?;
            u.send(u.get(this, "_units")?, "push", &[shape])?;
            alert = u.construct(u.class("survarium.controls.ResearchAlert")?, &[])?;
            u.set(
                alert,
                "scaleX",
                u.set(
                    alert,
                    "scaleY",
                    Number(
                        ((2.0)
                            * (u.number(u.plus(
                                u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                                u.get(u.class("survarium.controls.ResearchUnits")?, "RING")?,
                            ))))
                            / (54.0),
                    ),
                )?,
            )?;
            u.set(
                alert,
                "x",
                Number(((-54.0) * (u.number(u.get(alert, "scaleX")?))) / (2.0)),
            )?;
            u.set(
                alert,
                "y",
                Number(((-53.0) * (u.number(u.get(alert, "scaleY")?))) / (2.0)),
            )?;
            u.send(shape, "addChild", &[alert])?;
            u.send(u.get(this, "_alerts")?, "push", &[alert])?;
            timer = u.send(this, "makeTimer", &[])?;
            u.send(this, "addChild", &[timer])?;
            u.send(u.get(this, "_timers")?, "push", &[timer])?;
        }

        while u.compare(
            u.path(this, &["_units", "length"])?,
            u.get(units, "length")?,
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(
                this,
                "removeChild",
                &[u.send(u.get(this, "_units")?, "pop", &[])?],
            )?;
            u.send(
                this,
                "removeChild",
                &[u.send(u.get(this, "_timers")?, "pop", &[])?],
            )?;
            u.send(
                u.cast(
                    u.send(u.get(this, "_alerts")?, "pop", &[])?,
                    u.class("survarium.controls.ResearchAlert")?,
                ),
                "setState",
                &[Number(0.0)],
            )?;
        }

        while u.compare(i, u.get(units, "length")?, Comparison::Less) {
            u.iteration()?;
            unit = u.at(units, i)?;
            shape = u.at(u.get(this, "_units")?, i)?;
            u.set(
                shape,
                "x",
                Number(
                    ((u.number(i)) - (((u.number(u.get(units, "length")?)) - (1.0)) / (2.0)))
                        * (u.number(
                            u.get(u.class("survarium.controls.ResearchUnits")?, "SPACING")?,
                        )),
                ),
            )?;
            u.set(
                shape,
                "scaleX",
                u.set(
                    shape,
                    "scaleY",
                    if u.truth(u.get(unit, "local")?) {
                        u.get(u.class("survarium.controls.ResearchUnits")?, "INSIDE")?
                    } else {
                        Number(1.0)
                    },
                )?,
            )?;
            g = u.get(shape, "graphics")?;
            u.send(g, "clear", &[])?;
            u.send(g, "beginFill", &[Number(0.0), Number(0.45)])?;
            u.send(
                g,
                "drawCircle",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.plus(
                        u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                        u.get(u.class("survarium.controls.ResearchUnits")?, "RING")?,
                    ),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(
                g,
                "beginFill",
                &[
                    u.send(
                        u.class("survarium.controls.ResearchUnits")?,
                        "colourOf",
                        &[u.get(unit, "owner")?, own_team],
                    )?,
                    Number(0.9),
                ],
            )?;
            u.send(
                g,
                "drawCircle",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
            if ((!u.equals(
                u.get(unit, "capturing")?,
                u.get(u.class("survarium.controls.ResearchUnits")?, "NO_TEAM")?,
            )) && (u.compare(u.get(unit, "progress")?, Number(0.0), Comparison::Greater)))
                && (!((u.equals(u.get(unit, "owner")?, u.get(unit, "capturing")?))
                    && (u.compare(
                        u.get(unit, "progress")?,
                        Number(100.0),
                        Comparison::GreaterEqual,
                    ))))
            {
                u.send(
                    u.class("survarium.controls.ResearchUnits")?,
                    "drawRing",
                    &[
                        g,
                        u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                        u.get(u.class("survarium.controls.ResearchUnits")?, "RING")?,
                        Number((u.number(u.get(unit, "progress")?)) / (100.0)),
                        u.send(
                            u.class("survarium.controls.ResearchUnits")?,
                            "colourOf",
                            &[u.get(unit, "capturing")?, own_team],
                        )?,
                    ],
                )?;
            }
            u.send(
                u.class("survarium.controls.ResearchUnits")?,
                "drawLetter",
                &[
                    g,
                    u.get(unit, "cp_id")?,
                    u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                ],
            )?;
            alert = u.at(u.get(this, "_alerts")?, i)?;
            contested = Flag(u.truth({
                let test =
                    Flag(u.compare(u.get(unit, "inside_0")?, Number(0.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(u.get(unit, "inside_1")?, Number(0.0), Comparison::Greater))
                }
            }));
            advancing = Number(f64::from(u.int(
                if u.compare(u.get(unit, "inside_0")?, Number(0.0), Comparison::Greater) {
                    Number(0.0)
                } else {
                    if u.compare(u.get(unit, "inside_1")?, Number(0.0), Comparison::Greater) {
                        Number(1.0)
                    } else {
                        u.get(u.class("survarium.controls.ResearchUnits")?, "NO_TEAM")?
                    }
                },
            ) as u32));
            u.send(
                alert,
                "setState",
                &[u.send(
                    u.class("survarium.controls.ResearchAlert")?,
                    "forCapture",
                    &[own_team, advancing, u.get(unit, "left")?, contested],
                )?],
            )?;
            timer = u.at(u.get(this, "_timers")?, i)?;
            u.set(
                timer,
                "visible",
                Flag(u.compare(u.get(unit, "left")?, Number(0.0), Comparison::Greater)),
            )?;
            if u.truth(u.get(timer, "visible")?) {
                u.set(
                    timer,
                    "text",
                    u.send(
                        u.class("survarium.controls.ResearchUnits")?,
                        "timeText",
                        &[u.get(unit, "left")?],
                    )?,
                )?;
                u.set(
                    timer,
                    "x",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (u.number(u.get(shape, "x")?))
                                - ((u.number(u.get(timer, "width")?)) / (2.0)),
                        )],
                    )?,
                )?;
                u.set(
                    timer,
                    "y",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (u.number(u.plus(
                                u.get(u.class("survarium.controls.ResearchUnits")?, "RADIUS")?,
                                u.get(u.class("survarium.controls.ResearchUnits")?, "RING")?,
                            ))) * (u.number(u.get(shape, "scaleY")?)),
                        )],
                    )?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OWN", Number(4037352.0))?;
        u.set(this, "ENEMY", Number(15221821.0))?;
        u.set(this, "NOBODY", Number(9079434.0))?;
        u.set(this, "NO_TEAM", Number(2.0))?;
        u.set(this, "RADIUS", Number(14.0))?;
        u.set(this, "RING", Number(4.0))?;
        u.set(this, "SPACING", Number(48.0))?;
        u.set(this, "INSIDE", Number((34.0) / (24.0)))?;
        u.set(
            this,
            "TOP",
            u.plus(
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.plus(u.get(this, "RADIUS")?, u.get(this, "RING")?)))
                            * (u.number(u.get(this, "INSIDE")?)),
                    )],
                )?,
                Number(4.0),
            ),
        )?;
        u.set(this, "TIMER_SIZE", Number(16.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_units", u.list(&[]))?;
        u.set(this, "_alerts", u.list(&[]))?;
        u.set(this, "_timers", u.list(&[]))?;
        u.base_init(this, "survarium.controls.TopRow", &[])?;
        Ok(Undefined)
    }
}

pub mod revealed_mark {
    use super::*;
    pub const REVEALED_MARK: Panel = Panel {
        name: "survarium.controls.RevealedMark",
        base: "Shape",
        interfaces: &[],
        shared: &[Field("RADIUS", Kind::Number)],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RADIUS", Number(6.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Shape", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.5), Number(1703936.0), Number(1.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(16711680.0), Number(1.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.controls.RevealedMark")?, "RADIUS")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(
            this,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    Number(0.0),
                    Number(0.8),
                    Number(4.0),
                    Number(4.0),
                    Number(2.0),
                ],
            )?]),
        )?;
        Ok(Undefined)
    }
}

pub mod section_indicator {
    use super::*;
    pub const SECTION_INDICATOR: Panel = Panel {
        name: "survarium.controls.SectionIndicator",
        base: "scaleform.clik.controls.StatusIndicator",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("track", Kind::Reference),
            Field("shiftInterval", Kind::Uint),
            Field("_itemRenderer", Kind::Reference),
            Field("_cells", Kind::Reference),
            Field("_scaleRenderers", Kind::Boolean),
            Field("_snapInterval", Kind::Int),
            Field("_useSections", Kind::Boolean),
            Write("renderer", set_renderer),
            Write("value", set_value),
            Write("scaleRenders", set_scale_renders),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("updatePosition", update_position),
            Read("snapInterval", get_snap_interval),
            Write("snapInterval", set_snap_interval),
            Read("maximum", get_maximum),
            Write("maximum", set_maximum),
            Read("useSections", get_use_sections),
            Write("useSections", set_use_sections),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn set_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if u.equals(value, u.text("")) {
            return Ok(Undefined);
        }
        let class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
        if !class_ref.missing() {
            u.set(this, "_itemRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut new_value = Number(u.number(Value::arg(args, 0)));
        if u.compare(new_value, u.get(this, "minimum")?, Comparison::Less) {
            new_value = Number(u.number(u.get(this, "minimum")?));
        } else if u.compare(new_value, u.get(this, "maximum")?, Comparison::Greater) {
            new_value = Number(u.number(u.get(this, "maximum")?));
        }
        u.set(this, "_value", new_value)?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn set_scale_renders(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_scaleRenderers", value)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.plus(u.text("[ SectionIndicator: min:"), u.get(this, "minimum")?);
        Ok(u.coerce(
            u.add(&[
                u.text(" max:"),
                u.get(this, "maximum")?,
                u.text(" val:"),
                u.get(this, "value")?,
                u.text(" snap:"),
                u.get(this, "snapInterval")?,
                u.text(" ]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.StatusIndicator",
            "configUI",
            &[],
        )?;
        Ok(Undefined)
    }

    fn update_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut cell: Value;
        let mut pos: Value;
        let mut max_size: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setChildIndex", &[u.get(this, "track")?, Number(0.0)])?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_cells", "length"])?, Comparison::Less) {
            u.iteration()?;
            cell = u.at(u.get(this, "_cells")?, i)?;
            if u.truth(u.get(this, "_useSections")?) {
                pos = Number(f64::from(u.int(Number(
                    (u.number(i)) * (u.number(u.get(this, "snapInterval")?)),
                )) as u32));
                if u.compare(pos, u.get(this, "value")?, Comparison::Less) {
                    u.send(cell, "gotoAndStop", &[Number(1.0)])?;
                } else {
                    u.send(cell, "gotoAndStop", &[Number(2.0)])?;
                }
            } else {
                max_size = Number(f64::from(u.int(u.path(this, &["track", "width"])?)));
                u.set(
                    cell,
                    "width",
                    Number(
                        (u.number(max_size))
                            * ((u.number(u.get(this, "value")?))
                                / (u.number(u.get(this, "_maximum")?))),
                    ),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_snap_interval(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_snapInterval")?)))
    }

    fn set_snap_interval(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_snapInterval", value)?;
        u.send(this, "invalidate", &[u.text("settings")])?;
        Ok(Undefined)
    }

    fn get_maximum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(
            this,
            "scaleform.clik.controls.StatusIndicator",
            "maximum",
        )?)))
    }

    fn set_maximum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_maximum")?) {
            return Ok(Undefined);
        }
        u.base_set(
            this,
            "scaleform.clik.controls.StatusIndicator",
            "maximum",
            value,
        )?;
        u.send(this, "invalidate", &[u.text("settings")])?;
        Ok(Undefined)
    }

    fn get_use_sections(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_useSections")?)))
    }

    fn set_use_sections(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_useSections", value)?;
        u.send(this, "invalidate", &[u.text("settings")])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut j: Value;
        let cell_count: Value;
        let max_size: Value;
        let renderer_width: Value;
        let mut i: Value;
        let mut cell: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("settings")])?) {
            j = Number(0.0);
            while u.compare(j, u.path(this, &["_cells", "length"])?, Comparison::Less) {
                u.iteration()?;
                cell = u.at(u.get(this, "_cells")?, j)?;
                u.send(cell, "gotoAndStop", &[Number(1.0)])?;
                u.send(this, "removeChild", &[cell])?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
            u.set(u.get(this, "_cells")?, "length", Number(0.0))?;
            cell_count = Number(f64::from(u.int(if u.truth(u.get(this, "useSections")?) {
                Number(
                    (u.number(u.get(this, "maximum")?)) / (u.number(u.get(this, "snapInterval")?)),
                )
            } else {
                Number(1.0)
            }) as u32));
            max_size = Number(f64::from(u.int(u.path(this, &["track", "width"])?)));
            renderer_width = Number(
                ((u.number(max_size))
                    - (((u.number(cell_count)) - (1.0))
                        * (u.number(u.get(this, "shiftInterval")?))))
                    / (u.number(cell_count)),
            );
            i = Number(0.0);
            while u.compare(i, cell_count, Comparison::Less) {
                u.iteration()?;
                cell = u.construct(u.get(this, "_itemRenderer")?, &[])?;
                u.set(cell, "mouseEnabled", Flag(false))?;
                u.set(cell, "mouseChildren", Flag(false))?;
                u.put(u.get(this, "_cells")?, i, cell)?;
                u.send(cell, "gotoAndStop", &[Number(1.0)])?;
                u.set(cell, "width", renderer_width)?;
                u.set(
                    cell,
                    "x",
                    u.plus(
                        u.path(this, &["track", "x"])?,
                        Number(
                            (u.number(i))
                                * (u.number(u.plus(renderer_width, u.get(this, "shiftInterval")?))),
                        ),
                    ),
                )?;
                u.send(this, "addChild", &[cell])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        u.send(this, "updatePosition", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "shiftInterval", Number(1.0))?;
        u.set(this, "_cells", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_snapInterval", Number(1.0))?;
        u.set(this, "_useSections", Flag(true))?;
        u.base_init(this, "scaleform.clik.controls.StatusIndicator", &[])?;
        Ok(Undefined)
    }
}

pub mod section_status_indicator {
    use super::*;
    pub const SECTION_STATUS_INDICATOR: Panel = Panel {
        name: "survarium.controls.SectionStatusIndicator",
        base: "scaleform.clik.controls.StatusIndicator",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_progressRenderer", Kind::Reference),
            Field("_rendererStep", Kind::Uint),
            Field("_renderers", Kind::Reference),
            Write("rendererStep", set_renderer_step),
            Method("registerRenderer", register_renderer),
            Method("draw", draw),
            Method("updatePosition", update_position),
            Method("updateRenderers", update_renderers),
        ],
        start: None,
        create: Some(build),
    };

    fn set_renderer_step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_rendererStep", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn register_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_progressRenderer", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.StatusIndicator", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateRenderers", &[])?;
            u.send(this, "updatePosition", &[])?;
        }
        Ok(Undefined)
    }

    fn update_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;

        let renderer_count = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));
        let mut j = Number(0.0);

        while u.compare(j, renderer_count, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_renderers")?, j)?;
            u.send(
                renderer,
                "gotoAndStop",
                &[if u.compare(j, u.get(this, "_value")?, Comparison::Less) {
                    Number(1.0)
                } else {
                    Number(2.0)
                }],
            )?;
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;

        let mut nx: Value;
        let mut ny: Value;
        let renderer_count = Number(f64::from(u.int(u.get(this, "_maximum")?)));
        if !(u.truth(u.get(this, "_progressRenderer")?)) {
            return Ok(Undefined);
        }
        let mut j = Number(0.0);

        while u.compare(
            j,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_renderers")?, j)?;
            u.send(renderer, "gotoAndStop", &[Number(1.0)])?;
            if u.equals(u.get(renderer, "parent")?, this) {
                u.send(this, "removeChild", &[renderer])?;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        let mut i = Number(0.0);

        while u.compare(i, renderer_count, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "_renderers")?, i)?)) {
                renderer = u.construct(u.get(this, "_progressRenderer")?, &[])?;
                u.send(renderer, "gotoAndStop", &[Number(2.0)])?;
                u.put(u.get(this, "_renderers")?, i, renderer)?;
            } else {
                renderer = u.at(u.get(this, "_renderers")?, i)?;
            }
            u.send(this, "addChild", &[renderer])?;
            nx = Number(f64::from(u.int(Number(
                (u.number(u.get(this, "_rendererStep")?)) * (u.number(i)),
            )) as u32));
            ny = Number(0.0);
            u.set(renderer, "x", nx)?;
            u.set(renderer, "y", ny)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_renderers", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.controls.StatusIndicator", &[])?;
        Ok(Undefined)
    }
}

pub mod short_message {
    use super::*;
    pub const SHORT_MESSAGE: Panel = Panel {
        name: "survarium.controls.ShortMessage",
        base: "Object",
        interfaces: &[],
        shared: &[Field("FADE_MS", Kind::Int), Field("HOLD_FRAME", Kind::Int)],
        instance: &[
            Field("_clip", Kind::Reference),
            Field("_field", Kind::Reference),
            Field("_format", Kind::Reference),
            Field("_shown", Kind::Reference),
            Read("clip", get_clip),
            Read("text", get_text),
            Method("show", show),
            Method("fadeOut", fade_out),
            Method("draw", draw),
            Method("hide", hide),
            Method("alphaAt", alpha_at),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_clip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_clip")
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !u.get(this, "_shown")?.missing() {
                u.path(this, &["_shown", "text"])?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let size = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let hold_ms = Number(u.number(Value::arg(args, 2)));
        let now = Number(f64::from(u.int(Value::arg(args, 3))));

        let changed = Flag(u.truth({
            let test = {
                let test = Flag(u.get(this, "_shown")?.missing());
                if u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(u.path(this, &["_shown", "text"])?, text))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.path(this, &["_format", "size"])?, size))
            }
        }));
        u.set(
            this,
            "_shown",
            u.construct(
                u.class("Shown")?,
                &[
                    text,
                    Number(
                        (u.number(now))
                            - ((u.number(u.send(this, "alphaAt", &[now])?))
                                * (u.number(u.get(
                                    u.class("survarium.controls.ShortMessage")?,
                                    "FADE_MS",
                                )?))),
                    ),
                    u.plus(now, hold_ms),
                ],
            )?,
        )?;
        if u.truth(changed) {
            u.set(u.get(this, "_format")?, "size", size)?;
            u.set(
                u.get(this, "_field")?,
                "defaultTextFormat",
                u.get(this, "_format")?,
            )?;
            u.set(u.get(this, "_field")?, "text", text)?;
            u.send(
                u.get(this, "_field")?,
                "setTextFormat",
                &[u.get(this, "_format")?],
            )?;
        }
        u.set(u.get(this, "_clip")?, "visible", Flag(true))?;
        u.send(this, "draw", &[now])?;
        Ok(Undefined)
    }

    fn fade_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        if (!u.get(this, "_shown")?.missing())
            && (u.compare(
                u.path(this, &["_shown", "until"])?,
                now,
                Comparison::Greater,
            ))
        {
            u.set(
                this,
                "_shown",
                u.construct(
                    u.class("Shown")?,
                    &[
                        u.path(this, &["_shown", "text"])?,
                        u.path(this, &["_shown", "start"])?,
                        now,
                    ],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.get(this, "_shown")?.missing() {
            return Ok(Flag(false));
        }
        if u.compare(
            Number((u.number(now)) - (u.number(u.path(this, &["_shown", "until"])?))),
            u.get(u.class("survarium.controls.ShortMessage")?, "FADE_MS")?,
            Comparison::GreaterEqual,
        ) {
            u.send(this, "hide", &[])?;
            return Ok(Flag(false));
        }
        u.set(
            u.get(this, "_clip")?,
            "alpha",
            u.send(this, "alphaAt", &[now])?,
        )?;
        Ok(Flag(true))
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_shown", Null)?;
        u.set(u.get(this, "_clip")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn alpha_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.get(this, "_shown")?.missing() {
            return Ok(Number(0.0));
        }
        let fade_in = Number(
            ((u.number(now)) - (u.number(u.path(this, &["_shown", "start"])?)))
                / (u.number(u.get(u.class("survarium.controls.ShortMessage")?, "FADE_MS")?)),
        );
        let fade_out = Number(
            (1.0)
                - (((u.number(now)) - (u.number(u.path(this, &["_shown", "until"])?)))
                    / (u.number(u.get(u.class("survarium.controls.ShortMessage")?, "FADE_MS")?))),
        );
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(u.class("Math")?, "min", &[Number(1.0), fade_in, fade_out])?,
            ],
        )?)))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FADE_MS", Number(500.0))?;
        u.set(this, "HOLD_FRAME", Number(15.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_clip", clip)?;
        u.send(
            u.get(this, "_clip")?,
            "gotoAndStop",
            &[u.get(u.class("survarium.controls.ShortMessage")?, "HOLD_FRAME")?],
        )?;
        u.set(
            u.get(this, "_clip")?,
            "mouseEnabled",
            u.set(u.get(this, "_clip")?, "mouseChildren", Flag(false))?,
        )?;
        u.set(u.get(this, "_clip")?, "visible", Flag(false))?;
        u.set(
            this,
            "_field",
            u.path(this, &["_clip", "mc_text", "contextText"])?,
        )?;
        u.set(
            this,
            "_format",
            if u.compare(
                u.path(this, &["_field", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.send(u.get(this, "_field")?, "getTextFormat", &[])?
            } else {
                u.path(this, &["_field", "defaultTextFormat"])?
            },
        )?;
        u.set(
            u.get(this, "_field")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        Ok(Undefined)
    }
}

pub mod sponge_log_icon {
    use super::*;
    pub const SPONGE_LOG_ICON: Panel = Panel {
        name: "survarium.controls.SpongeLogIcon",
        base: "Bitmap",
        interfaces: &[],
        shared: &[
            Field("ICON", Kind::Int),
            Field("WIDTH", Kind::Int),
            Field("HEIGHT", Kind::Int),
            Field("PIXELS", Kind::Reference),
            Field("picture", Kind::Reference),
            Method("draw", draw),
        ],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut column: Value;
        let mut line: Value;
        if u.get(this, "picture")?.missing() {
            u.set(
                this,
                "picture",
                u.construct(
                    u.class("BitmapData")?,
                    &[
                        u.get(this, "WIDTH")?,
                        u.get(this, "HEIGHT")?,
                        Flag(true),
                        Number(0.0),
                    ],
                )?,
            )?;
            row = Number(0.0);
            while u.compare(row, u.get(this, "HEIGHT")?, Comparison::Less) {
                u.iteration()?;
                line = u.coerce(u.at(u.get(this, "PIXELS")?, row)?, Kind::String);
                column = Number(0.0);
                while u.compare(column, u.get(this, "WIDTH")?, Comparison::Less) {
                    u.iteration()?;
                    u.send(
                        u.get(this, "picture")?,
                        "setPixel32",
                        &[
                            column,
                            row,
                            Number(f64::from(u.int(u.builtin(
                                Builtin::ParseInt,
                                &[
                                    u.send(
                                        line,
                                        "substr",
                                        &[Number((u.number(column)) * (8.0)), Number(8.0)],
                                    )?,
                                    Number(16.0),
                                ],
                            )?) as u32)),
                        ],
                    )?;
                    column = Number(f64::from(u.int(Number((u.number(column)) + 1.0))));
                }
                row = Number(f64::from(u.int(Number((u.number(row)) + 1.0))));
            }
        }
        u.get(this, "picture")
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ICON", Number(17.0))?;
        u.set(this, "WIDTH", Number(29.0))?;
        u.set(this, "HEIGHT", Number(21.0))?;
        u.set(this, "PIXELS", u.list(&[u.text("000000000000000000000000000000000000000000000000000000000000000051f9f9f9e1fdfdfdfdfdfdfdccfcfcfc68fafafa12e3e3e3000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"), u.text("0000000000000000000000000000000000000000000000000000000007b6b6b6d7fdfdfdfffffffffffffffffffffffffffffffffbfdfdfdd2fdfdfdbcfcfcfcb2fcfcfc9bfcfcfc68fafafa22f0f0f0000000000000000000000000000000000000000000000000000000000000000000000000"), u.text("00000000000000000000000000000000000000000000000007b6b6b6a7fcfcfcfffffffff5fbfbfbe1e9e9e9fffffffffffffffffffffffffcfdfdfd8bfbfbfb4df8f8f8d5fdfdfdffffffffffffffffc8fcfcfc59f9f9f903555555000000000000000000000000000000000000000000000000"), u.text("000000000000000000000000000000000000000046f8f8f8d9fdfdfdffffffffadfbfbfb622c2c2c67000000c6cacacaffffffffffffffff90787878550000004c0000009ebebebefffffffffffffffff0fcfcfcbcfcfcfcb6fcfcfc39f6f6f60000000000000000000000000000000000000000"), u.text("00000000000000000000000008bfbfbf94fcfcfcffffffffffffffffe0fdfdfd471616166700000061000000a1b3b3b3fffffffffefbfbfb8a6b6b6b6500000066919191e7f9f9f9ffffffffffffffff7d49494951000000271a1a1a66f8f8f86ffafafa02000000000000000000000000000000"), u.text("00000000000000000fddddddbffcfcfcffffffffffffffffffffffffeef1f1f19d9191918cafafafa2f7f7f7fbfdfdfdc9e6e6e66e1a1a1aafadadaddef7f7f7fffdfdfdbafcfcfc7ebebebec8ccccccbabcbcbc600000004c0000004900000053c8c8c89bfcfcfc020000000000000000000000"), u.text("000000001becececd0fdfdfdfffffffff9fdfdfd7ca9a9a990787878ebeeeeeeffffffffe8fdfdfdb6fcfcfcfdfdfdfd7fc1c1c167000000680a0a0af0fcfcfcedfdfdfd190000005c00000080505050ffffffffa6f3f3f314e6e6e60200000042707070ffffffff83fbfbfb0000000000000000"), u.text("74fbfbfbf3fdfdfdffffffffffffffff92a9a9a96700000067000000bec1c1c1ebf0f0f03247474728000000acd4d4d4eef1f1f17178787836e3e3e3f5fbfbfbffffffff8968686850161616a8e5e5e5e5f4f4f4a3d5d5d5e0fdfdfdabfcfcfcd7fdfdfdfffffffffefcfcfc39f6f6f600000000"), u.text("f9fdfdfdffffffffffffffffffffffff7c4848486500000039707070ecfafafadbe5e5e5670000005d000000c3dcdcdcffffffffffffffffffffffffcbfcfcfc90878787ccd7d7d7f7fdfdfdffffffff5adadada670000006d888888fdfdfdfdfffffffffffffffffaf9f9f9c1e7e7e700000000"), u.text("edfdfdfdffffffffffffffffffffffffd4d9d9d98ad4d4d4e4fdfdfdffffffffffffffffd4e1e1e1d1fbfbfbffffffffe5f4f4f4e4ebebebffffffff4ac4c4c4610000006a0c0c0ce1f9f9f9ffffffff657e7e7e5900000038000000b1c0c0c0ffffffffabbcbcbc68000000b5b7b7b717000000"), u.text("a5fcfcfcffffffffffffffffffffffffffffffffe6fcfcfcd5fdfdfdffffffffffffffffffffffffcbfcfcfc3cf6f6f64500000068050505dfe4e4e4b5b6b6b65200000020000000c9e2e2e2ebeeeeee6800000020000000000000003fa6a6a6f6f6f6f66a0c0c0c670000009589898947000000"), u.text("16e8e8e8e5ebebebffffffffffffffffcfd5d5d54b0707072e000000acb8b8b8ffffffffffffffff85999999540000006700000059000000c2d4d4d4fcfbfbfb9fececec94fcfcfcfdfdfdfdfffcfcfc9f949494181515151fefefefa0fcfcfccbebebeb670000003400000046f8f8f834000000"), u.text("00000000533d3d3de8eaeaeaffffffff83585858670000005c000000939c9c9cffffffffffffffffc5cacaca520000001f3a3a3a5efafafaf7fdfdfdfffffffffffffffffffdfdfd99fcfcfc75858585d0ddddddffffffffffffffffffffffffbbf5f5f5600000000880808059f9f9f921000000"), u.text("0000000009000000a0afafafffffffffc3c7c7c74c17171706808080c2fcfcfcffffffffffffffffffffffffecfafafaf9fdfdfdd0fdfdfdabfcfcfcecf4f4f4ffffffffb5dcdcdc3c000000660000006f222222f2fbfbfbffffffffffffffffd9ededed4c00000081fbfbfb27f2f2f21d000000"), u.text("00000000000000004de5e5e5ffffffffffffffffe5fbfbfbe1fdfdfdfffffffff2fbfbfbedf0f0f0ffffffffffffffff8bfbfbfb050000002600000069131313b9bababac9cfcfcf670000003e00000024474747eff5f5f5fffffffffffffffffcfbfbfb9ebebebe60fafafa0200000025000000"), u.text("0000000000000000000000008bcdcdcdfcfbfbfbffffffffc7fbfbfb10bfbfbf4e00000067000000d2d7d7d7ffffffff826c6c6c6400000054000000450000005c0000009e939393d0e9e9e9a0fcfcfce1fdfdfdfffffffffffffffffffcfcfcccd2d2d26b565656000000003400000010000000"), u.text("0000000000000000000000001d0000007c484848c0c3c3c3f6f8f8f8908f8f8f80505050a6a9a9a9fcfbfbfbffffffffadaaaaaa38000000000000000000000005000000360000008eb4b4b4fffffffffffffffffcfdfdfdc5d2d2d2815555556700000064000000310000002600000000000000"), u.text("000000000000000000000000000000002e000000650000006e1a1a1a8896969690f8f8f8c2fcfcfcf2fdfdfdfffffffff7f7f7f766d7d7d70acccccc000000000355555522f0f0f093dcdcdcfcfbfbfbb2d7d7d7714a4a4a670000006700000066000000450000000f0000000000000000000000"), u.text("00000000000000000000000000000000000000000f0000003c0000006100000021000000120000002e0000007a4747479d919191aae0e0e0d0fdfdfdeafdfdfdfcfdfdfdd3fdfdfd81fbfbfb3e676767670000006700000065000000420000001200000000000000000000000000000000000000"), u.text("000000000000000000000000000000000000000000000000000000000500000021000000380000004e000000610000006700000061000000240000000500000000000000020000000e00000034000000640000003d0000000f000000000000000000000000000000000000000000000000000000"), u.text("0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000f000000250000003d000000540000005d0000006500000055000000340000000b0000000000000000000000000000000000000000000000000000000000000000000000")]))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(
            this,
            "Bitmap",
            &[u.send(u.class("survarium.controls.SpongeLogIcon")?, "draw", &[])?],
        )?;
        u.set(this, "y", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod top_row {
    use super::*;
    pub const TOP_ROW: Panel = Panel {
        name: "survarium.controls.TopRow",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("_centredTo", Kind::Number),
            Field("_centredAt", Kind::Number),
            Method("centreIndicator", centre_indicator),
        ],
        instance: &[
            Method("followIndicator", follow_indicator),
            Read("contentBottom", get_content_bottom),
        ],
        start: None,
        create: Some(build),
    };

    fn follow_indicator(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let indicator = Value::arg(args, 0);
        let centre = Number(u.number(Value::arg(args, 1)));
        let top = Number(u.number(Value::arg(args, 2)));

        if ((u.get(this, "stage")?.missing()) || (u.get(this, "parent")?.missing()))
            || (u.get(indicator, "parent")?.missing())
        {
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.controls.TopRow")?,
            "centreIndicator",
            &[indicator, centre],
        )?;
        let anchor = u.send(
            u.get(this, "parent")?,
            "globalToLocal",
            &[u.send(
                indicator,
                "localToGlobal",
                &[u.construct(u.class("Point")?, &[centre, top])?],
            )?],
        )?;
        if !u.equals(
            u.get(this, "x")?,
            u.send(u.class("Math")?, "round", &[u.get(anchor, "x")?])?,
        ) {
            u.set(
                this,
                "x",
                u.send(u.class("Math")?, "round", &[u.get(anchor, "x")?])?,
            )?;
        }
        if !u.equals(
            u.get(this, "y")?,
            u.send(u.class("Math")?, "round", &[u.get(anchor, "y")?])?,
        ) {
            u.set(
                this,
                "y",
                u.send(u.class("Math")?, "round", &[u.get(anchor, "y")?])?,
            )?;
        }
        Ok(Undefined)
    }

    fn centre_indicator(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let indicator = Value::arg(args, 0);
        let centre = Number(u.number(Value::arg(args, 1)));

        let middle = u.send(
            u.get(indicator, "parent")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    Number((u.number(u.path(indicator, &["stage", "stageWidth"])?)) / (2.0)),
                    Number(0.0),
                ],
            )?],
        )?;
        let to = Number(
            (u.number(u.get(middle, "x")?))
                - ((u.number(centre)) * (u.number(u.get(indicator, "scaleX")?))),
        );
        if (u.equals(to, u.get(this, "_centredTo")?))
            && (u.equals(u.get(indicator, "x")?, u.get(this, "_centredAt")?))
        {
            return Ok(Undefined);
        }
        u.set(indicator, "x", to)?;
        u.set(this, "_centredTo", to)?;
        u.set(this, "_centredAt", u.get(indicator, "x")?)?;
        Ok(Undefined)
    }

    fn get_content_bottom(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(0.0))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod voice_speakers {
    use super::*;
    pub const VOICE_SPEAKERS: Panel = Panel {
        name: "survarium.controls.VoiceSpeakers",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("ROW_HEIGHT", Kind::Number),
            Field("MAX_ROWS", Kind::Uint),
            Field("FADE_DELAY", Kind::Number),
            Field("FADE_S", Kind::Number),
            Field("TEXT_SIZE", Kind::Number),
            Field("SPEAKER_WIDTH", Kind::Number),
            Field("SPEAKER_MIDDLE", Kind::Number),
            Field("SPEAKER", Kind::Uint),
            Field("OPPONENT_SPEAKER", Kind::Uint),
            Field("OPPONENT", Kind::String),
            Field("NAME", Kind::Uint),
            Method("drawSpeaker", draw_speaker),
        ],
        instance: &[
            Field("_rows", Kind::Reference),
            Field("_format", Kind::Reference),
            Field("_embed", Kind::Boolean),
            Method("update", update),
            Method("clear", clear),
            Method("rowOf", row_of),
            Method("fade", fade),
            Method("drop", drop),
            Method("place", place),
            Method("makeRow", make_row),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let speakers = Value::arg(args, 0);

        let mut name: Value;

        let mut row: Value;
        let talking = u.list(&[]);
        let colours = u.list(&[]);
        let mut i = Number(0.0);
        while (u.compare(
            u.plus(i, Number(1.0)),
            u.get(speakers, "length")?,
            Comparison::Less,
        )) && (u.compare(
            u.get(talking, "length")?,
            u.get(u.class("survarium.controls.VoiceSpeakers")?, "MAX_ROWS")?,
            Comparison::Less,
        )) {
            u.iteration()?;
            u.send(talking, "push", &[u.string(u.at(speakers, i)?)])?;
            u.send(
                colours,
                "push",
                &[
                    if u.equals(
                        u.at(speakers, u.plus(i, Number(1.0)))?,
                        u.get(u.class("survarium.controls.VoiceSpeakers")?, "OPPONENT")?,
                    ) {
                        u.get(
                            u.class("survarium.controls.VoiceSpeakers")?,
                            "OPPONENT_SPEAKER",
                        )?
                    } else {
                        u.get(u.class("survarium.controls.VoiceSpeakers")?, "SPEAKER")?
                    },
                ],
            )?;
            i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
        }
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(row, "talking")?))
                    && (u.compare(
                        u.send(talking, "indexOf", &[u.get(row, "name")?])?,
                        Number(0.0),
                        Comparison::Less,
                    ))
                {
                    u.set(row, "talking", Flag(false))?;
                    u.send(this, "fade", &[row])?;
                }
            }
        }
        i = Number(0.0);
        while u.compare(i, u.get(talking, "length")?, Comparison::Less) {
            u.iteration()?;
            name = u.coerce(u.at(talking, i)?, Kind::String);
            row = u.send(this, "rowOf", &[name])?;
            if (!row.missing()) && (!u.equals(u.get(row, "speaker")?, u.at(colours, i)?)) {
                u.set(row, "speaker", u.at(colours, i)?)?;
                u.send(
                    u.class("survarium.controls.VoiceSpeakers")?,
                    "drawSpeaker",
                    &[u.path(row, &["mark", "graphics"])?, u.get(row, "speaker")?],
                )?;
            }
            if (!row.missing()) && (u.truth(u.get(row, "talking")?)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if !row.missing() {
                u.send(
                    u.get(this, "_rows")?,
                    "splice",
                    &[
                        u.send(u.get(this, "_rows")?, "indexOf", &[row])?,
                        Number(1.0),
                    ],
                )?;
            } else {
                row = u.send(this, "makeRow", &[name, u.at(colours, i)?])?;
            }
            u.set(row, "talking", Flag(true))?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "killTweensOf",
                &[u.get(row, "sprite")?],
            )?;
            u.set(u.get(row, "sprite")?, "alpha", Number(1.0))?;
            u.send(u.get(this, "_rows")?, "unshift", &[row])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "place", &[])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(
                    u.class("com.greensock.TweenLite")?,
                    "killTweensOf",
                    &[u.get(row, "sprite")?],
                )?;
                u.send(this, "removeChild", &[u.get(row, "sprite")?])?;
            }
        }
        u.set(this, "_rows", u.list(&[]))?;
        Ok(Undefined)
    }

    fn row_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let mut row: Value;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.equals(u.get(row, "name")?, name) {
                    return Ok(row);
                }
            }
        }
        Ok(Null)
    }

    fn fade(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(row, "sprite")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(row, "sprite")?,
                u.get(u.class("survarium.controls.VoiceSpeakers")?, "FADE_S")?,
                u.record(&[
                    (
                        "delay",
                        u.get(u.class("survarium.controls.VoiceSpeakers")?, "FADE_DELAY")?,
                    ),
                    ("alpha", Number(0.0)),
                    ("onComplete", u.get(this, "drop")?),
                    ("onCompleteParams", u.list(&[row])),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn drop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        let at = Number(f64::from(u.int(u.send(
            u.get(this, "_rows")?,
            "indexOf",
            &[row],
        )?)));
        if (u.compare(at, Number(0.0), Comparison::GreaterEqual))
            && (!(u.truth(u.get(row, "talking")?)))
        {
            u.send(u.get(this, "_rows")?, "splice", &[at, Number(1.0)])?;
            u.send(this, "removeChild", &[u.get(row, "sprite")?])?;
            u.send(this, "place", &[])?;
        }
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_rows", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.get(u.at(u.get(this, "_rows")?, i)?, "sprite")?,
                "y",
                Number(
                    (u.number(i))
                        * (u.number(
                            u.get(u.class("survarium.controls.VoiceSpeakers")?, "ROW_HEIGHT")?,
                        )),
                ),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn make_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let speaker = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let sprite = u.construct(u.class("Sprite")?, &[])?;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "defaultTextFormat", u.get(this, "_format")?)?;
        u.set(field, "embedFonts", u.get(this, "_embed")?)?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(field, "text", name)?;
        u.set(field, "x", Number(-(u.number(u.get(field, "width")?))))?;
        u.set(
            field,
            "y",
            Number(
                (u.number(u.get(
                    u.class("survarium.controls.VoiceSpeakers")?,
                    "SPEAKER_MIDDLE",
                )?)) - ((u.number(u.get(field, "height")?)) / (2.0)),
            ),
        )?;
        u.send(sprite, "addChild", &[field])?;
        let mark = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.class("survarium.controls.VoiceSpeakers")?,
            "drawSpeaker",
            &[u.get(mark, "graphics")?, speaker],
        )?;
        u.set(
            mark,
            "x",
            Number(
                ((u.number(u.get(field, "x")?))
                    - (u.number(u.get(
                        u.class("survarium.controls.VoiceSpeakers")?,
                        "SPEAKER_WIDTH",
                    )?)))
                    - (2.0),
            ),
        )?;
        u.send(sprite, "addChild", &[mark])?;
        u.send(this, "addChild", &[sprite])?;
        Ok(u.record(&[
            ("sprite", sprite),
            ("mark", mark),
            ("name", name),
            ("speaker", speaker),
            ("talking", Flag(false)),
        ]))
    }

    fn draw_speaker(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let colour = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(g, "clear", &[])?;
        u.send(g, "lineStyle", &[])?;
        u.send(g, "beginFill", &[colour, Number(1.0)])?;
        u.send(
            g,
            "drawRect",
            &[Number(2.0), Number(9.0), Number(5.0), Number(8.0)],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "beginFill", &[colour, Number(1.0)])?;
        u.send(g, "moveTo", &[Number(7.0), Number(9.0)])?;
        u.send(g, "lineTo", &[Number(13.0), Number(4.0)])?;
        u.send(g, "lineTo", &[Number(13.0), Number(22.0)])?;
        u.send(g, "lineTo", &[Number(7.0), Number(17.0)])?;
        u.send(g, "lineTo", &[Number(7.0), Number(9.0)])?;
        u.send(g, "endFill", &[])?;
        u.send(g, "lineStyle", &[Number(2.0), colour, Number(1.0)])?;
        u.send(g, "moveTo", &[Number(16.0), Number(9.0)])?;
        u.send(
            g,
            "curveTo",
            &[Number(18.0), Number(13.0), Number(16.0), Number(17.0)],
        )?;
        u.send(g, "moveTo", &[Number(19.0), Number(6.0)])?;
        u.send(
            g,
            "curveTo",
            &[Number(22.5), Number(13.0), Number(19.0), Number(20.0)],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ROW_HEIGHT", Number(25.0))?;
        u.set(this, "MAX_ROWS", Number(10.0))?;
        u.set(this, "FADE_DELAY", Number(0.5))?;
        u.set(this, "FADE_S", Number(1.0))?;
        u.set(this, "TEXT_SIZE", Number(16.0))?;
        u.set(this, "SPEAKER_WIDTH", Number(24.0))?;
        u.set(this, "SPEAKER_MIDDLE", Number(13.0))?;
        u.set(this, "SPEAKER", Number(7584255.0))?;
        u.set(this, "OPPONENT_SPEAKER", Number(16744576.0))?;
        u.set(this, "OPPONENT", u.text("opponent"))?;
        u.set(this, "NAME", Number(16777215.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_rows", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
        u.set(this, "_embed", u.get(source, "embedFonts")?)?;
        u.set(
            this,
            "_format",
            if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
                u.send(source, "getTextFormat", &[])?
            } else {
                u.get(source, "defaultTextFormat")?
            },
        )?;
        u.set(
            u.get(this, "_format")?,
            "size",
            u.get(u.class("survarium.controls.VoiceSpeakers")?, "TEXT_SIZE")?,
        )?;
        u.set(
            u.get(this, "_format")?,
            "color",
            u.get(u.class("survarium.controls.VoiceSpeakers")?, "NAME")?,
        )?;
        u.set(u.get(this, "_format")?, "align", u.text("left"))?;
        Ok(Undefined)
    }
}
