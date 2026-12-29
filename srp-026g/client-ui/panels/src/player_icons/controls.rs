use super::*;

pub mod artefact_mark {
    use super::*;
    pub const ARTEFACT_MARK: Panel = Panel {
        name: "survarium.controls.ArtefactMark",
        base: "Shape",
        interfaces: &[],
        shared: &[Field("GLOW", Kind::Uint)],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GLOW", Number(16049826.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let radius = Number(u.number(Value::arg(args, 0)));

        u.base_init(this, "Shape", &[])?;
        let g = u.get(this, "graphics")?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.45)])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                Number((u.number(radius)) * (1.25)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            g,
            "lineStyle",
            &[
                u.send(
                    u.class("Math")?,
                    "max",
                    &[Number(1.0), Number((u.number(radius)) * (0.16))],
                )?,
                u.get(u.class("survarium.controls.ArtefactMark")?, "GLOW")?,
                Number(0.85),
            ],
        )?;
        u.send(g, "drawCircle", &[Number(0.0), Number(0.0), radius])?;
        u.send(g, "lineStyle", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(u.class("survarium.controls.ArtefactMark")?, "GLOW")?,
                Number(1.0),
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                Number((u.number(radius)) * (0.56)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "beginFill", &[Number(16777215.0), Number(0.9)])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number((-(u.number(radius))) * (0.18)),
                Number((-(u.number(radius))) * (0.18)),
                Number((u.number(radius)) * (0.2)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.set(
            this,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    u.get(u.class("survarium.controls.ArtefactMark")?, "GLOW")?,
                    Number(0.9),
                    Number(6.0),
                    Number(6.0),
                    Number(2.0),
                ],
            )?]),
        )?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod hud_icon_layer {
    use super::*;
    pub const HUD_ICON_LAYER: Panel = Panel {
        name: "survarium.controls.HUDIconLayer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("to_dir", Kind::Number),
            Field("FIRST_OBJECT", Kind::Uint),
            Field("ENEMY_RGB", Kind::Uint),
        ],
        instance: &[
            Field("_objectsHidden", Kind::Boolean),
            Field("_markers", Kind::Reference),
            Field("markersById", Kind::Reference),
            Field("_freezeMask", Kind::Uint),
            Method("freezeMarkers", freeze_markers),
            Field("_timeInterval", Kind::Uint),
            Field("_class", Kind::Reference),
            Field("_enemyIds", Kind::Reference),
            Field("enemiesShown", Kind::Boolean),
            Field("_carriersShown", Kind::Boolean),
            Field("_playerTeam", Kind::Uint),
            Field("_research", Kind::Reference),
            Field("_researchLayer", Kind::Reference),
            Field("_researchTarget", Kind::Number),
            Field("_researchFade", Kind::Reference),
            Write("objectsHidden", set_objects_hidden),
            Method("canShow", can_show),
            Method("isEnemy", is_enemy),
            Read("carriersShown", get_carriers_shown),
            Write("carriersShown", set_carriers_shown),
            Method("research_markers", research_markers),
            Method("setResearchAiming", set_research_aiming),
            Method("onResearchFade", on_research_fade),
            Method("register_icon_renderer", register_icon_renderer),
            Method("create_player_icon", create_player_icon),
            Method("set_enemy_icon_ids", set_enemy_icon_ids),
            Method("set_player_team", set_player_team),
            Method("set_player_icon_team", set_player_icon_team),
            Method("set_player_icon_name", set_player_icon_name),
            Method("set_player_icon_type", set_player_icon_type),
            Method("set_player_icon_container", set_player_icon_container),
            Method("set_player_icon_rotation", set_player_icon_rotation),
            Method("set_player_icon_label", set_player_icon_label),
            Method("set_player_icon_glow", set_player_icon_glow),
            Method("set_player_time_interval", set_player_time_interval),
            Method("set_player_icon_pos", set_player_icon_pos),
            Method("set_player_icon_visible", set_player_icon_visible),
            Method("set_player_icon_props", set_player_icon_props),
            Method("set_player_name_visible", set_player_name_visible),
            Method("set_player_icon_alpha", set_player_icon_alpha),
            Method("set_player_color", set_player_color),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn freeze_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let changed = Number(f64::from(u.int(Number(f64::from(
            u.int(u.get(this, "_freezeMask")?) ^ u.int(mask),
        ))) as u32));
        u.set(this, "_freezeMask", mask)?;
        let mut place = Number(0.0);
        while u.compare(place, Number(20.0), Comparison::Less) {
            u.iteration()?;
            if (u.truth(u.at(u.get(this, "_markers")?, place)?))
                && (u.truth(Number(f64::from(
                    u.int(changed)
                        & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(place) as u32)))),
                ))))
            {
                u.set(
                    u.at(u.get(this, "_markers")?, place)?,
                    "frozen",
                    Flag(!u.equals(
                        Number(f64::from(
                            u.int(mask)
                                & u.int(Number(f64::from(
                                    (1_i32).wrapping_shl(u.int(place) as u32),
                                ))),
                        )),
                        Number(0.0),
                    )),
                )?;
            }
            place = Number(f64::from(u.int(Number((u.number(place)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_objects_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hidden = Flag(u.truth(Value::arg(args, 0)));
        let mut id: Value;
        u.set(this, "_objectsHidden", hidden)?;
        u.set(
            u.get(this, "_researchLayer")?,
            "visible",
            Flag(!(u.truth(hidden))),
        )?;
        if u.truth(hidden) {
            {
                let iteration_values = u.get(this, "_markers")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    id = key_of;
                    if u.compare(
                        Number(f64::from(u.int(id) as u32)),
                        u.get(u.class("survarium.controls.HUDIconLayer")?, "FIRST_OBJECT")?,
                        Comparison::GreaterEqual,
                    ) {
                        u.set(u.at(u.get(this, "_markers")?, id)?, "visible", Flag(false))?;
                    }
                }
            }
        }
        Ok(Undefined)
    }

    fn can_show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let renderer = Value::arg(args, 1);
        if (u.truth(u.get(this, "_objectsHidden")?))
            && (u.compare(
                id,
                u.get(u.class("survarium.controls.HUDIconLayer")?, "FIRST_OBJECT")?,
                Comparison::GreaterEqual,
            ))
        {
            return Ok(Flag(false));
        }
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!u.equals(u.get(renderer, "kind")?, Number(0.0)));
                if u.truth(test) {
                    test
                } else {
                    u.get(this, "enemiesShown")?
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.send(u.get(this, "_enemyIds")?, "indexOf", &[id])?,
                    Number(-1.0),
                ))
            }
        })))
    }

    fn is_enemy(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(!u.equals(
            u.send(u.get(this, "_enemyIds")?, "indexOf", &[id])?,
            Number(-1.0),
        )))
    }

    fn get_carriers_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_carriersShown")?)))
    }

    fn set_carriers_shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let mut id: Value;
        u.set(this, "_carriersShown", value)?;
        {
            let iteration_values = u.get(this, "_markers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = key_of;
                u.set(
                    u.cast(
                        u.at(u.get(this, "_markers")?, id)?,
                        u.class("survarium.controls.HUDMarker")?,
                    ),
                    "artefactCarry",
                    value,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn research_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let mut at: Value;
        let mut contested: Value;
        let mut advancing_at: Value;
        let mut marker: Value;
        let own_team = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(0.0))?) as u32))) as u32,
        ));
        let count = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(1.0))?) as u32))) as u32,
        ));
        let aim_at = Number(f64::from(
            u.int(u.plus(Number(2.0), Number((11.0) * (u.number(count))))) as u32,
        ));
        u.send(
            this,
            "setResearchAiming",
            &[{
                let test = {
                    let test = Flag(u.compare(count, Number(0.0), Comparison::Greater));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(aim_at, u.get(values, "length")?, Comparison::Less))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(
                        Number(f64::from(u.int(u.at(values, aim_at)?) as u32)),
                        Number(0.0),
                    ))
                }
            }],
        )?;
        let mut i = Number(0.0);

        while u.compare(
            u.path(this, &["_research", "length"])?,
            count,
            Comparison::Less,
        ) {
            u.iteration()?;
            marker = u.construct(u.class("survarium.controls.ResearchMarker")?, &[])?;
            u.set(marker, "visible", Flag(false))?;
            u.send(u.get(this, "_researchLayer")?, "addChild", &[marker])?;
            u.send(u.get(this, "_research")?, "push", &[marker])?;
        }

        while u.compare(i, u.path(this, &["_research", "length"])?, Comparison::Less) {
            u.iteration()?;
            marker = u.at(u.get(this, "_research")?, i)?;
            at = Number(f64::from(
                u.int(u.plus(Number(2.0), Number((10.0) * (u.number(i))))) as u32,
            ));
            contested =
                Number(f64::from(
                    u.int(u.add(&[Number(2.0), Number((10.0) * (u.number(count))), i])) as u32,
                ));
            if ((u.compare(i, count, Comparison::GreaterEqual))
                || (u.compare(
                    u.plus(at, Number(9.0)),
                    u.get(values, "length")?,
                    Comparison::GreaterEqual,
                )))
                || (u.equals(
                    Number(f64::from(
                        u.int(u.at(values, u.plus(at, Number(1.0)))?) as u32
                    )),
                    Number(0.0),
                ))
            {
                u.send(marker, "hide", &[])?;
            } else {
                advancing_at = Number(f64::from(u.int(u.add(&[aim_at, Number(1.0), i])) as u32));
                u.send(
                    marker,
                    "update",
                    &[
                        Number(f64::from(u.int(u.at(values, at)?) as u32)),
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(5.0)))?) as u32
                        )),
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(6.0)))?) as u32
                        )),
                        Number(u.number(u.at(values, u.plus(at, Number(7.0)))?)),
                        Number(u.number(u.at(values, u.plus(at, Number(8.0)))?)),
                        Flag(!u.equals(
                            Number(f64::from(
                                u.int(u.at(values, u.plus(at, Number(9.0)))?) as u32
                            )),
                            Number(0.0),
                        )),
                        own_team,
                        Number(u.number(u.at(values, u.plus(at, Number(4.0)))?)),
                        {
                            let test = Flag(u.compare(
                                contested,
                                u.get(values, "length")?,
                                Comparison::Less,
                            ));
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(!u.equals(
                                    Number(f64::from(u.int(u.at(values, contested)?) as u32)),
                                    Number(0.0),
                                ))
                            }
                        },
                        if u.compare(advancing_at, u.get(values, "length")?, Comparison::Less) {
                            Number(f64::from(u.int(u.at(values, advancing_at)?) as u32))
                        } else {
                            Number(2.0)
                        },
                    ],
                )?;
                u.send(
                    marker,
                    "place",
                    &[
                        Number(u.number(u.at(values, u.plus(at, Number(2.0)))?)),
                        Number((u.number(u.at(values, u.plus(at, Number(3.0)))?)) - (5.0)),
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_research_aiming(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let aiming = Flag(u.truth(Value::arg(args, 0)));

        let target = Number(u.number(if u.truth(aiming) {
            Number(0.0)
        } else {
            Number(1.0)
        }));
        if u.equals(target, u.get(this, "_researchTarget")?) {
            return Ok(Undefined);
        }
        u.send(this, "onResearchFade", &[Null])?;
        u.set(this, "_researchTarget", target)?;
        u.set(
            this,
            "_researchFade",
            u.record(&[
                ("from", u.path(this, &["_researchLayer", "alpha"])?),
                ("to", target),
                (
                    "started",
                    Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?) as u32)),
                ),
                (
                    "duration",
                    if u.truth(aiming) {
                        Number(200.0)
                    } else {
                        Number(300.0)
                    },
                ),
            ]),
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onResearchFade")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_research_fade(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_researchFade")?.missing() {
            return Ok(Undefined);
        }
        let elapsed = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            (f64::from(u.int(u.builtin(Builtin::Time, &[])?) as u32))
                - (f64::from(u.int(u.path(this, &["_researchFade", "started"])?) as u32)),
        )) as u32))) as u32));
        let t = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    (u.number(elapsed)) / (u.number(u.path(this, &["_researchFade", "duration"])?)),
                ),
            ],
        )?));
        let eased = Number(((u.number(t)) * (u.number(t))) * ((3.0) - ((2.0) * (u.number(t)))));
        u.set(
            u.get(this, "_researchLayer")?,
            "alpha",
            u.plus(
                u.path(this, &["_researchFade", "from"])?,
                Number(
                    ((u.number(u.path(this, &["_researchFade", "to"])?))
                        - (u.number(u.path(this, &["_researchFade", "from"])?)))
                        * (u.number(eased)),
                ),
            ),
        )?;
        if u.equals(t, Number(1.0)) {
            u.set(this, "_researchFade", Null)?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onResearchFade")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn register_icon_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let renderer_class = Value::arg(args, 1);
        u.put(u.get(this, "_class")?, kind, renderer_class)?;
        Ok(Undefined)
    }

    fn create_player_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let kind = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let base_scale = Number(u.number(Value::arg(args, 2)));

        let renderer = u.cast(
            u.construct(u.at(u.get(this, "_class")?, kind)?, &[])?,
            u.class("survarium.controls.HUDMarker")?,
        );
        u.set(renderer, "baseScale", base_scale)?;
        if u.equals(kind, Number(0.0)) {
            u.set(
                u.cast(u.get(renderer, "textField")?, u.class("TextField")?),
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "CENTER")?,
            )?;
            u.set(u.get(renderer, "textField")?, "visible", Flag(false))?;
        }
        u.set(renderer, "kind", kind)?;
        u.set(renderer, "frozen", {
            let test = Flag(u.compare(id, Number(20.0), Comparison::Less));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    Number(f64::from(
                        u.int(u.get(this, "_freezeMask")?)
                            & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(id) as u32)))),
                    )),
                    Number(0.0),
                ))
            }
        })?;
        u.set(renderer, "artefactCarry", u.get(this, "_carriersShown")?)?;
        u.put(u.get(this, "_markers")?, id, renderer)?;
        u.put(u.get(this, "markersById")?, id, renderer)?;
        u.set(renderer, "visible", Flag(false))?;
        u.send(this, "addChild", &[renderer])?;
        Ok(Undefined)
    }

    fn set_enemy_icon_ids(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_enemyIds", value)?;
        Ok(Undefined)
    }

    fn set_player_team(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_playerTeam", team)?;
        Ok(Undefined)
    }

    fn set_player_icon_team(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let team = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(u.at(u.get(this, "_markers")?, id)?, "team", team)?;
        Ok(Undefined)
    }

    fn set_player_icon_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let str = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(u.at(u.get(this, "_markers")?, id)?, "setName", &[str])?;
        Ok(Undefined)
    }

    fn set_player_icon_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let type_ = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(u.at(u.get(this, "_markers")?, id)?, "type", type_)?;
        Ok(Undefined)
    }

    fn set_player_icon_container(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let container = Flag(u.truth(Value::arg(args, 1)));
        u.set(u.at(u.get(this, "_markers")?, id)?, "container", container)?;
        Ok(Undefined)
    }

    fn set_player_icon_rotation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let rot = Number(u.number(Value::arg(args, 1)));
        u.set(
            u.at(u.get(this, "_markers")?, id)?,
            "rotation",
            Number(
                (u.number(rot))
                    * (u.number(u.get(u.class("survarium.controls.HUDIconLayer")?, "to_dir")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(u.at(u.get(this, "_markers")?, id)?, "label", label)?;
        Ok(Undefined)
    }

    fn set_player_icon_glow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bool = Flag(u.truth(Value::arg(args, 1)));
        u.set(u.at(u.get(this, "_markers")?, id)?, "glow", bool)?;
        Ok(Undefined)
    }

    fn set_player_time_interval(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut v_marker: Value;
        {
            let iteration_values = u.get(this, "_markers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                v_marker = u.at(iteration_values, key_of)?;
                u.set(v_marker, "delay", value)?;
            }
        }
        Ok(Undefined)
    }

    fn set_player_icon_pos(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let pos_x = Number(u.number(Value::arg(args, 1)));
        let pos_y = Number(u.number(Value::arg(args, 2)));
        let scale = Number(u.number(Value::arg(args, 3)));

        let renderer = u.at(u.get(this, "_markers")?, id)?;
        if !(u.truth(renderer)) {
            return Ok(Undefined);
        }
        u.set(renderer, "x", pos_x)?;
        u.set(renderer, "y", pos_y)?;
        u.set(
            renderer,
            "scaleX",
            u.set(
                renderer,
                "scaleY",
                Number((u.number(scale)) * (u.number(u.get(renderer, "baseScale")?))),
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_player_icon_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bool = Flag(u.truth(Value::arg(args, 1)));
        let can_be_visible: Value;
        if u.truth(u.at(u.get(this, "_markers")?, id)?) {
            if u.truth(bool) {
                can_be_visible = Flag(u.truth(u.send(
                    this,
                    "canShow",
                    &[id, u.at(u.get(this, "_markers")?, id)?],
                )?));
                if u.truth(can_be_visible) {
                    u.set(u.at(u.get(this, "_markers")?, id)?, "visible", Flag(true))?;
                }
            } else {
                u.set(u.at(u.get(this, "_markers")?, id)?, "visible", Flag(false))?;
            }
        }
        Ok(Undefined)
    }

    fn set_player_icon_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let props = Value::arg(args, 0);

        let can_be_visible: Value;
        let text_field: Value;
        let new_name: Value;
        let color_transfor: Value;
        let color: Value;
        let filter: Value;
        let id = Number(f64::from(u.int(u.get(props, "id")?)));
        let renderer = u.at(u.get(this, "_markers")?, id)?;
        if !(u.truth(renderer)) {
            return Ok(Undefined);
        }
        if !u.get(props, "modifier_visible")?.missing() {
            u.set(renderer, "container", u.get(props, "modifier_visible")?)?;
        }
        let icon_visible = Flag(u.truth({
            let test = Flag(u.equals(u.get(props, "visible")?, Flag(true)));
            if u.truth(test) {
                test
            } else {
                Flag(u.get(props, "visible")?.missing())
            }
        }));
        if u.truth(icon_visible) {
            can_be_visible = Flag(u.truth(u.send(this, "canShow", &[id, renderer])?));
            if u.truth(can_be_visible) {
                if !u.get(props, "visible")?.missing() {
                    u.set(renderer, "visible", u.get(props, "visible")?)?;
                }
                if !u.get(props, "x")?.missing() {
                    u.set(renderer, "x", u.get(props, "x")?)?;
                    u.set(renderer, "y", u.get(props, "y")?)?;
                    u.set(
                        renderer,
                        "scaleX",
                        u.set(
                            renderer,
                            "scaleY",
                            Number(
                                (u.number(u.get(props, "z")?))
                                    * (u.number(u.get(renderer, "baseScale")?)),
                            ),
                        )?,
                    )?;
                }
            } else {
                u.set(renderer, "visible", Flag(false))?;
                return Ok(Undefined);
            }
            text_field = u.get(renderer, "textField")?;
            if u.truth(text_field) {
                if !u.get(props, "name")?.missing() {
                    new_name = u.coerce(u.get(props, "name")?, Kind::String);
                    u.send(renderer, "setName", &[new_name])?;
                }
                if !u.get(props, "name_visible")?.missing() {
                    if u.truth(u.get(props, "name_visible")?) {
                        u.send(renderer, "showName", &[])?;
                    } else {
                        u.send(renderer, "hideName", &[])?;
                    }
                }
            }
            if (!u.get(props, "rgb")?.missing()) || (u.truth(u.send(this, "isEnemy", &[id])?)) {
                color_transfor = u.construct(u.class("ColorTransform")?, &[])?;
                color = Number(f64::from(
                    u.int(if u.truth(u.send(this, "isEnemy", &[id])?) {
                        u.get(u.class("survarium.controls.HUDIconLayer")?, "ENEMY_RGB")?
                    } else {
                        Number(f64::from(u.int(u.get(props, "rgb")?) as u32))
                    }) as u32,
                ));
                u.set(color_transfor, "color", color)?;
                u.set(renderer, "iconColour", color_transfor)?;
                if u.truth(text_field) {
                    u.set(renderer, "nameColor", color)?;
                    if u.truth(u.get(text_field, "filters")?) {
                        filter = u.at(u.get(text_field, "filters")?, Number(0.0))?;
                        u.set(filter, "color", color)?;
                    }
                }
            }
            if !u.get(props, "a")?.missing() {
                u.set(
                    renderer,
                    "alpha",
                    Number((u.number(u.get(props, "a")?)) / (255.0)),
                )?;
            }
        } else {
            u.set(renderer, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn set_player_name_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bool = Flag(u.truth(Value::arg(args, 1)));

        let mk = u.at(u.get(this, "_markers")?, id)?;
        if !(u.truth(mk)) {
            return Ok(Undefined);
        }
        if u.truth(bool) {
            u.send(mk, "showName", &[])?;
        } else {
            u.send(mk, "hideName", &[])?;
        }
        Ok(Undefined)
    }

    fn set_player_icon_alpha(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let alpha = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let renderer = u.at(u.get(this, "_markers")?, id)?;
        if u.truth(renderer) {
            u.set(renderer, "alpha", Number((u.number(alpha)) / (255.0)))?;
        }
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

        let filter: Value;
        let color = Number(f64::from(
            u.int(if u.truth(u.send(this, "isEnemy", &[id])?) {
                u.get(u.class("survarium.controls.HUDIconLayer")?, "ENEMY_RGB")?
            } else {
                Number(f64::from(
                    u.int(Number(f64::from(
                        u.int(Number(f64::from((u.int(red)).wrapping_shl(16_i32 as u32))))
                            | u.int(Number(f64::from((u.int(green)).wrapping_shl(8_i32 as u32)))),
                    ))) | u.int(blue),
                ))
            }) as u32,
        ));
        let color_transfor = u.construct(u.class("ColorTransform")?, &[])?;
        u.set(color_transfor, "color", color)?;
        u.set(
            color_transfor,
            "alphaOffset",
            Number((u.number(alpha)) - (255.0)),
        )?;
        let renderer = u.at(u.get(this, "_markers")?, id)?;
        u.set(renderer, "iconColour", color_transfor)?;
        if u.truth(u.get(renderer, "textField")?) {
            u.set(renderer, "nameColor", color)?;
        }
        if (u.truth(u.get(renderer, "textField")?))
            && (u.truth(u.get(
                u.cast(u.get(renderer, "textField")?, u.class("TextField")?),
                "filters",
            )?))
        {
            filter = u.at(
                u.get(
                    u.cast(u.get(renderer, "textField")?, u.class("TextField")?),
                    "filters",
                )?,
                Number(0.0),
            )?;
            u.set(filter, "color", color)?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "to_dir",
            Number((180.0) / (u.number(u.get(u.class("Math")?, "PI")?))),
        )?;
        u.set(this, "FIRST_OBJECT", Number(37.0))?;
        u.set(this, "ENEMY_RGB", Number(16711680.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_markers", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "markersById", u.list(&[]))?;
        u.set(this, "_timeInterval", Number(500.0))?;
        u.set(this, "_class", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_enemyIds", u.list(&[]))?;
        u.set(this, "_research", u.list(&[]))?;
        u.set(this, "_researchTarget", Number(1.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(
            this,
            "_researchLayer",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(u.get(this, "_researchLayer")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "_researchLayer")?, "mouseChildren", Flag(false))?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "_researchLayer")?, Number(0.0)],
        )?;
        Ok(Undefined)
    }
}

pub mod hud_marker {
    use super::*;
    pub const HUD_MARKER: Panel = Panel {
        name: "survarium.controls.HUDMarker",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("_labelClass", Kind::Reference),
            Field("_labelShift", Kind::Int),
            Field("FROZEN_COLOR", Kind::Uint),
            Method("setLabelRendererClass", set_label_renderer_class),
        ],
        instance: &[
            Field("textField", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("icon_box", Kind::Reference),
            Field("baseScale", Kind::Number),
            Field("team", Kind::Uint),
            Field("kind", Kind::Uint),
            Field("_tm", Kind::Reference),
            Field("_visibleTarget", Kind::Boolean),
            Field("_labelRenderer", Kind::Reference),
            Field("_nameColor", Kind::Uint),
            Field("_iconColour", Kind::Reference),
            Field("_frozen", Kind::Boolean),
            Field("_carrying", Kind::Boolean),
            Field("_artefactCarry", Kind::Boolean),
            Field("_artefactMark", Kind::Reference),
            Write("type", set_type),
            Write("iconColour", set_icon_colour),
            Write("label", set_label),
            Write("nameColor", set_name_color),
            Method("setName", set_name),
            Write("frozen", set_frozen),
            Method("applyNameColor", apply_name_color),
            Method("applyIconColour", apply_icon_colour),
            Write("glow", set_glow),
            Write("container", set_container),
            Read("carrying", get_carrying),
            Write("artefactCarry", set_artefact_carry),
            Read("artefactMarkShown", get_artefact_mark_shown),
            Method("showCarryMark", show_carry_mark),
            Write("delay", set_delay),
            Method("showName", show_name),
            Method("hideName", hide_name),
            Method("resetTimer", reset_timer),
            Method("handleTimerShow", handle_timer_show),
            Method("handleTimerHide", handle_timer_hide),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_label_renderer_class(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelClass", value)?;
        Ok(Undefined)
    }

    fn set_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.get(this, "icon")?,
            "gotoAndStop",
            &[u.plus(value, Number(1.0))],
        )?;
        if u.truth(u.get(this, "_frozen")?) {
            u.send(this, "applyIconColour", &[])?;
        }
        Ok(Undefined)
    }

    fn set_icon_colour(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_iconColour", value)?;
        u.send(this, "applyIconColour", &[])?;
        Ok(Undefined)
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.truth(value) {
            if !(u.truth(u.get(this, "_labelRenderer")?)) {
                u.set(
                    this,
                    "_labelRenderer",
                    u.construct(
                        u.get(u.class("survarium.controls.HUDMarker")?, "_labelClass")?,
                        &[],
                    )?,
                )?;
            }
            u.set(
                u.get(this, "_labelRenderer")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
            u.set(u.get(this, "_labelRenderer")?, "text", value)?;
            u.send(this, "addChild", &[u.get(this, "_labelRenderer")?])?;
            u.send(u.get(this, "_labelRenderer")?, "validateNow", &[])?;
            u.set(
                u.get(this, "_labelRenderer")?,
                "x",
                u.add(&[
                    u.path(this, &["icon", "x"])?,
                    u.path(this, &["icon", "width"])?,
                    u.get(u.class("survarium.controls.HUDMarker")?, "_labelShift")?,
                ]),
            )?;
            u.set(
                u.get(this, "_labelRenderer")?,
                "y",
                Number(
                    ((u.number(u.path(this, &["textField", "y"])?))
                        - (u.number(u.path(this, &["_labelRenderer", "height"])?)))
                        - (u.number(
                            u.get(u.class("survarium.controls.HUDMarker")?, "_labelShift")?,
                        )),
                ),
            )?;
        } else if u.truth(u.get(this, "_labelRenderer")?) {
            u.send(this, "removeChild", &[u.get(this, "_labelRenderer")?])?;
            u.set(this, "_labelRenderer", Null)?;
        }
        Ok(Undefined)
    }

    fn set_name_color(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_nameColor", value)?;
        u.send(this, "applyNameColor", &[])?;
        Ok(Undefined)
    }

    fn set_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if !u.equals(u.path(this, &["textField", "text"])?, value) {
            u.set(u.get(this, "textField")?, "text", value)?;
        }
        if u.truth(u.get(this, "_frozen")?) {
            u.send(this, "applyNameColor", &[])?;
        }
        Ok(Undefined)
    }

    fn set_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_frozen")?) {
            return Ok(Undefined);
        }
        u.set(this, "_frozen", value)?;
        u.send(this, "applyNameColor", &[])?;
        u.send(this, "applyIconColour", &[])?;
        Ok(Undefined)
    }

    fn apply_name_color(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textField")?) {
            u.set(
                u.get(this, "textField")?,
                "textColor",
                if u.truth(u.get(this, "_frozen")?) {
                    u.get(u.class("survarium.controls.HUDMarker")?, "FROZEN_COLOR")?
                } else {
                    u.get(this, "_nameColor")?
                },
            )?;
        }
        Ok(Undefined)
    }

    fn apply_icon_colour(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ice: Value;

        let mut colour = if !u.get(this, "_iconColour")?.missing() {
            u.get(this, "_iconColour")?
        } else {
            u.construct(u.class("ColorTransform")?, &[])?
        };
        if u.truth(u.get(this, "_frozen")?) {
            ice = u.construct(u.class("ColorTransform")?, &[])?;
            u.set(
                ice,
                "color",
                u.get(u.class("survarium.controls.HUDMarker")?, "FROZEN_COLOR")?,
            )?;
            u.set(ice, "alphaMultiplier", u.get(colour, "alphaMultiplier")?)?;
            u.set(ice, "alphaOffset", u.get(colour, "alphaOffset")?)?;
            colour = ice;
        }
        let mut i = Number(0.0);
        while (!u.get(this, "icon")?.missing())
            && (u.compare(i, u.path(this, &["icon", "numChildren"])?, Comparison::Less))
        {
            u.iteration()?;
            if u.equals(
                u.get(u.send(u.get(this, "icon")?, "getChildAt", &[i])?, "name")?,
                u.text("renderer"),
            ) {
                u.set(
                    u.get(
                        u.send(u.get(this, "icon")?, "getChildAt", &[i])?,
                        "transform",
                    )?,
                    "colorTransform",
                    colour,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn set_glow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if (!(u.truth(u.get(this, "icon")?))) || (!(u.truth(u.path(this, &["icon", "glow"])?))) {
            return Ok(Undefined);
        }
        u.set(u.path(this, &["icon", "glow"])?, "visible", value)?;
        u.send(
            u.path(this, &["icon", "glow"])?,
            "gotoAndPlay",
            &[Number(2.0)],
        )?;
        Ok(Undefined)
    }

    fn set_container(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_carrying", value)?;
        u.send(this, "showCarryMark", &[])?;
        Ok(Undefined)
    }

    fn get_carrying(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_carrying")?)))
    }

    fn set_artefact_carry(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_artefactCarry", value)?;
        u.send(this, "showCarryMark", &[])?;
        Ok(Undefined)
    }

    fn get_artefact_mark_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_artefactMark")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["_artefactMark", "visible"])?
            }
        })))
    }

    fn show_carry_mark(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let box_: Value;
        if u.truth(u.get(this, "icon_box")?) {
            u.set(u.get(this, "icon_box")?, "visible", {
                let test = u.get(this, "_carrying")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(this, "_artefactCarry")?)))
                }
            })?;
        }
        if (((u.truth(u.get(this, "_artefactCarry")?)) && (u.truth(u.get(this, "_carrying")?)))
            && (!(u.truth(u.get(this, "_artefactMark")?))))
            && (u.truth(u.get(this, "icon_box")?))
        {
            box_ = u.send(u.get(this, "icon_box")?, "getBounds", &[this])?;
            u.set(
                this,
                "_artefactMark",
                u.construct(
                    u.class("survarium.controls.ArtefactMark")?,
                    &[Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "max",
                            &[u.get(box_, "width")?, u.get(box_, "height")?],
                        )?)) / (2.0),
                    )],
                )?,
            )?;
            u.set(
                u.get(this, "_artefactMark")?,
                "x",
                u.plus(
                    u.get(box_, "x")?,
                    Number((u.number(u.get(box_, "width")?)) / (2.0)),
                ),
            )?;
            u.set(
                u.get(this, "_artefactMark")?,
                "y",
                u.plus(
                    u.get(box_, "y")?,
                    Number((u.number(u.get(box_, "height")?)) / (2.0)),
                ),
            )?;
            u.send(this, "addChild", &[u.get(this, "_artefactMark")?])?;
        }
        if u.truth(u.get(this, "_artefactMark")?) {
            u.set(u.get(this, "_artefactMark")?, "visible", {
                let test = u.get(this, "_artefactCarry")?;
                if !u.truth(test) {
                    test
                } else {
                    u.get(this, "_carrying")?
                }
            })?;
        }
        Ok(Undefined)
    }

    fn set_delay(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(u.get(this, "_tm")?, "delay", value)?;
        Ok(Undefined)
    }

    fn show_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "_visibleTarget")?, Flag(true)) {
            return Ok(Undefined);
        }
        u.set(this, "_visibleTarget", Flag(true))?;
        if !(u.truth(u.path(this, &["textField", "visible"])?)) {
            u.send(u.get(this, "_tm")?, "reset", &[])?;
            u.send(u.get(this, "_tm")?, "start", &[])?;
            u.send(
                u.get(this, "_tm")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerShow")?,
                ],
            )?;
        } else {
            u.send(
                u.get(this, "_tm")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerHide")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn hide_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "_visibleTarget")?, Flag(false)) {
            return Ok(Undefined);
        }
        u.set(this, "_visibleTarget", Flag(false))?;
        if u.truth(u.path(this, &["textField", "visible"])?) {
            u.send(u.get(this, "_tm")?, "reset", &[])?;
            u.send(u.get(this, "_tm")?, "start", &[])?;
            u.send(
                u.get(this, "_tm")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerHide")?,
                ],
            )?;
        } else {
            u.send(
                u.get(this, "_tm")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerShow")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn reset_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(
            u.get(this, "_tm")?,
            "hasEventListener",
            &[u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?],
        )?) {
            u.send(
                u.get(this, "_tm")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerShow")?,
                ],
            )?;
            u.send(
                u.get(this, "_tm")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "handleTimerHide")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_timer_show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_tm")?,
            "removeEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                u.get(this, "handleTimerShow")?,
            ],
        )?;
        u.set(u.get(this, "textField")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_timer_hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_tm")?,
            "removeEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                u.get(this, "handleTimerHide")?,
            ],
        )?;
        u.set(u.get(this, "textField")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_labelShift", Number(5.0))?;
        u.set(this, "FROZEN_COLOR", Number(6734591.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_tm",
            u.construct(u.class("Timer")?, &[Number(500.0), Number(1.0)])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        if u.truth(u.get(this, "textField")?) {
            u.set(
                this,
                "_nameColor",
                u.path(this, &["textField", "textColor"])?,
            )?;
        }
        if u.truth(u.get(this, "icon_box")?) {
            u.set(u.get(this, "icon_box")?, "visible", Flag(false))?;
        }
        if (u.truth(u.get(this, "icon")?)) && (u.truth(u.path(this, &["icon", "glow"])?)) {
            u.set(u.path(this, &["icon", "glow"])?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }
}

pub mod research_marker {
    use super::*;
    pub const RESEARCH_MARKER: Panel = Panel {
        name: "survarium.controls.ResearchMarker",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("OWN", Kind::Uint),
            Field("ENEMY", Kind::Uint),
            Field("NOBODY", Kind::Uint),
            Field("NO_TEAM", Kind::Uint),
            Field("SIZE", Kind::Number),
            Field("SIZE_INSIDE", Kind::Number),
            Field("ALPHA", Kind::Number),
            Field("FILL_ALPHA", Kind::Number),
            Field("LIFT", Kind::Number),
            Field("NEAR", Kind::Number),
            Field("FAR", Kind::Number),
            Field("SMALLEST", Kind::Number),
            Field("RADIUS", Kind::Number),
            Field("RING", Kind::Number),
            Field("ART", Kind::Number),
            Method("colourOf", colour_of),
            Method("drawActive", draw_active),
            Method("drawLetter", draw_letter),
            Method("drawRing", draw_ring),
        ],
        instance: &[
            Field("_art", Kind::Reference),
            Field("_icon", Kind::Reference),
            Field("_active", Kind::Reference),
            Field("_alert", Kind::Reference),
            Field("_cpId", Kind::Uint),
            Field("_owner", Kind::Uint),
            Field("_capturing", Kind::Uint),
            Field("_progress", Kind::Number),
            Field("_ownTeam", Kind::Uint),
            Field("_scale", Kind::Number),
            Field("_placedX", Kind::Number),
            Field("_placedY", Kind::Number),
            Method("update", update),
            Method("place", place),
            Method("hide", hide),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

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

    fn draw_active(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let half = Number(u.number(Value::arg(args, 1)));

        let mut sx: Value;
        let mut sy: Value;
        let arm = Number((u.number(half)) * (0.35));
        u.send(
            g,
            "lineStyle",
            &[Number(2.0), Number(16777215.0), Number(1.0)],
        )?;
        {
            let iteration_values = u.list(&[Number(-1.0), Number(1.0)]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                sx = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                {
                    let iteration_values = u.list(&[Number(-1.0), Number(1.0)]);
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        sy = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                        u.send(
                            g,
                            "moveTo",
                            &[
                                Number((u.number(sx)) * (u.number(half))),
                                Number((u.number(sy)) * ((u.number(half)) - (u.number(arm)))),
                            ],
                        )?;
                        u.send(
                            g,
                            "lineTo",
                            &[
                                Number((u.number(sx)) * (u.number(half))),
                                Number((u.number(sy)) * (u.number(half))),
                            ],
                        )?;
                        u.send(
                            g,
                            "lineTo",
                            &[
                                Number((u.number(sx)) * ((u.number(half)) - (u.number(arm)))),
                                Number((u.number(sy)) * (u.number(half))),
                            ],
                        )?;
                    }
                }
            }
        }
        u.send(g, "lineStyle", &[])?;
        Ok(Undefined)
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

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cp_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let owner0 = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let capturing = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let progress = Number(u.number(Value::arg(args, 3)));
        let left = Number(u.number(Value::arg(args, 4)));
        let inside = Flag(u.truth(Value::arg(args, 5)));
        let own_team = Number(f64::from(u.int(Value::arg(args, 6)) as u32));
        let metres = Number(u.number(Value::arg(args, 7)));
        let contested = Flag(u.truth(Value::arg(args, 8)));
        let advancing = Number(f64::from(
            u.int(
                args.get(9)
                    .copied()
                    .unwrap_or(u.get(u.class("survarium.controls.ResearchMarker")?, "NO_TEAM")?),
            ) as u32,
        ));

        let g: Value;

        let near = Number(u.number(u.send(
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
                            ((u.number(metres))
                                - (u.number(u.get(
                                    u.class("survarium.controls.ResearchMarker")?,
                                    "NEAR",
                                )?)))
                                / ((u.number(
                                    u.get(u.class("survarium.controls.ResearchMarker")?, "FAR")?,
                                )) - (u.number(u.get(
                                    u.class("survarium.controls.ResearchMarker")?,
                                    "NEAR",
                                )?))),
                        ),
                    ],
                )?,
            ],
        )?));
        let scale = Number(
            (((1.0)
                - (((1.0)
                    - (u.number(
                        u.get(u.class("survarium.controls.ResearchMarker")?, "SMALLEST")?,
                    )))
                    * (u.number(near))))
                * (u.number(if u.truth(inside) {
                    u.get(u.class("survarium.controls.ResearchMarker")?, "SIZE_INSIDE")?
                } else {
                    u.get(u.class("survarium.controls.ResearchMarker")?, "SIZE")?
                })))
                / ((2.0)
                    * (u.number(u.plus(
                        u.get(u.class("survarium.controls.ResearchMarker")?, "RADIUS")?,
                        u.get(u.class("survarium.controls.ResearchMarker")?, "RING")?,
                    )))),
        );
        if !u.equals(scale, u.get(this, "_scale")?) {
            u.set(this, "scaleX", u.set(this, "scaleY", scale)?)?;
            u.set(this, "_scale", scale)?;
        }
        if ((((!u.equals(cp_id, u.get(this, "_cpId")?))
            || (!u.equals(owner0, u.get(this, "_owner")?)))
            || (!u.equals(capturing, u.get(this, "_capturing")?)))
            || (!u.equals(progress, u.get(this, "_progress")?)))
            || (!u.equals(own_team, u.get(this, "_ownTeam")?))
        {
            u.set(this, "_cpId", cp_id)?;
            u.set(this, "_owner", owner0)?;
            u.set(this, "_capturing", capturing)?;
            u.set(this, "_progress", progress)?;
            u.set(this, "_ownTeam", own_team)?;
            g = u.path(this, &["_icon", "graphics"])?;
            u.send(g, "clear", &[])?;
            u.send(
                g,
                "lineStyle",
                &[
                    Number(1.5),
                    u.send(
                        u.class("survarium.controls.ResearchMarker")?,
                        "colourOf",
                        &[owner0, own_team],
                    )?,
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "beginFill",
                &[
                    u.send(
                        u.class("survarium.controls.ResearchMarker")?,
                        "colourOf",
                        &[owner0, own_team],
                    )?,
                    u.get(u.class("survarium.controls.ResearchMarker")?, "FILL_ALPHA")?,
                ],
            )?;
            u.send(
                g,
                "drawCircle",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.controls.ResearchMarker")?, "RADIUS")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(g, "lineStyle", &[])?;
            if ((!u.equals(
                capturing,
                u.get(u.class("survarium.controls.ResearchMarker")?, "NO_TEAM")?,
            )) && (u.compare(progress, Number(0.0), Comparison::Greater)))
                && (!((u.equals(owner0, capturing))
                    && (u.compare(progress, Number(100.0), Comparison::GreaterEqual))))
            {
                u.send(
                    u.class("survarium.controls.ResearchMarker")?,
                    "drawRing",
                    &[
                        g,
                        u.get(u.class("survarium.controls.ResearchMarker")?, "RADIUS")?,
                        u.get(u.class("survarium.controls.ResearchMarker")?, "RING")?,
                        Number((u.number(progress)) / (100.0)),
                        u.send(
                            u.class("survarium.controls.ResearchMarker")?,
                            "colourOf",
                            &[capturing, own_team],
                        )?,
                    ],
                )?;
            }
            u.send(
                u.class("survarium.controls.ResearchMarker")?,
                "drawLetter",
                &[
                    g,
                    cp_id,
                    u.get(u.class("survarium.controls.ResearchMarker")?, "RADIUS")?,
                ],
            )?;
        }
        if !u.equals(u.path(this, &["_active", "visible"])?, inside) {
            u.set(u.get(this, "_active")?, "visible", inside)?;
        }
        u.send(
            u.get(this, "_alert")?,
            "setState",
            &[u.send(
                u.class("survarium.controls.ResearchAlert")?,
                "forCapture",
                &[own_team, advancing, left, contested],
            )?],
        )?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        if !u.equals(x, u.get(this, "_placedX")?) {
            u.set(this, "x", x)?;
            u.set(this, "_placedX", x)?;
        }
        if !u.equals(y, u.get(this, "_placedY")?) {
            u.set(this, "y", y)?;
            u.set(this, "_placedY", y)?;
        }
        if !(u.truth(u.get(this, "visible")?)) {
            u.set(this, "visible", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "visible")?) {
            u.set(this, "visible", Flag(false))?;
        }
        u.send(u.get(this, "_alert")?, "setState", &[Number(0.0)])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OWN", Number(4037352.0))?;
        u.set(this, "ENEMY", Number(15221821.0))?;
        u.set(this, "NOBODY", Number(9079434.0))?;
        u.set(this, "NO_TEAM", Number(2.0))?;
        u.set(this, "SIZE", Number(24.0))?;
        u.set(this, "SIZE_INSIDE", Number(34.0))?;
        u.set(this, "ALPHA", Number(0.55))?;
        u.set(this, "FILL_ALPHA", Number(0.12))?;
        u.set(this, "LIFT", Number(5.0))?;
        u.set(this, "NEAR", Number(15.0))?;
        u.set(this, "FAR", Number(150.0))?;
        u.set(this, "SMALLEST", Number(1.0))?;
        u.set(this, "RADIUS", Number(12.0))?;
        u.set(this, "RING", Number(3.0))?;
        u.set(
            this,
            "ART",
            Number((u.number(u.plus(u.get(this, "RADIUS")?, u.get(this, "RING")?))) / (23.0)),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(
            this,
            "alpha",
            u.get(u.class("survarium.controls.ResearchMarker")?, "ALPHA")?,
        )?;
        u.set(this, "_art", u.construct(u.class("Sprite")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "_art")?])?;
        u.set(this, "_icon", u.construct(u.class("Shape")?, &[])?)?;
        u.send(u.get(this, "_art")?, "addChild", &[u.get(this, "_icon")?])?;
        u.set(this, "_active", u.construct(u.class("Shape")?, &[])?)?;
        u.send(
            u.class("survarium.controls.ResearchMarker")?,
            "drawActive",
            &[
                u.path(this, &["_active", "graphics"])?,
                u.add(&[
                    u.get(u.class("survarium.controls.ResearchMarker")?, "RADIUS")?,
                    u.get(u.class("survarium.controls.ResearchMarker")?, "RING")?,
                    Number(3.0),
                ]),
            ],
        )?;
        u.set(u.get(this, "_active")?, "visible", Flag(false))?;
        u.send(u.get(this, "_art")?, "addChild", &[u.get(this, "_active")?])?;
        u.set(
            this,
            "_alert",
            u.construct(u.class("survarium.controls.ResearchAlert")?, &[])?,
        )?;
        u.set(
            u.get(this, "_alert")?,
            "scaleX",
            u.set(
                u.get(this, "_alert")?,
                "scaleY",
                Number(
                    (1.016)
                        * (u.number(u.get(u.class("survarium.controls.ResearchMarker")?, "ART")?)),
                ),
            )?,
        )?;
        u.set(
            u.get(this, "_alert")?,
            "x",
            Number(
                ((-27.0) * (1.016))
                    * (u.number(u.get(u.class("survarium.controls.ResearchMarker")?, "ART")?)),
            ),
        )?;
        u.set(
            u.get(this, "_alert")?,
            "y",
            Number(
                ((-26.0) * (1.016))
                    * (u.number(u.get(u.class("survarium.controls.ResearchMarker")?, "ART")?)),
            ),
        )?;
        u.send(u.get(this, "_art")?, "addChild", &[u.get(this, "_alert")?])?;
        Ok(Undefined)
    }
}

pub mod smoke_mark {
    use super::*;
    pub const SMOKE_MARK: Panel = Panel {
        name: "survarium.controls.SmokeMark",
        base: "Shape",
        interfaces: &[],
        shared: &[
            Field("WHITE", Kind::Uint),
            Field("TOXIC", Kind::Uint),
            Field("CENTRE_Y", Kind::Number),
            Field("RADIUS", Kind::Number),
            Field("BODY", Kind::Reference),
            Field("HEAD", Kind::Reference),
            Field("LEVER", Kind::Reference),
            Field("BODY_INSIDE", Kind::Reference),
            Method("fill", fill),
        ],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn fill(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let points = Value::arg(args, 1);
        let colour = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        u.send(g, "beginFill", &[colour, Number(1.0)])?;
        u.send(
            g,
            "moveTo",
            &[u.at(points, Number(0.0))?, u.at(points, Number(1.0))?],
        )?;
        let mut i = Number(f64::from(u.int(Number(2.0))));
        while u.compare(i, u.get(points, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                g,
                "lineTo",
                &[u.at(points, i)?, u.at(points, u.plus(i, Number(1.0)))?],
            )?;
            i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
        }
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WHITE", Number(16777215.0))?;
        u.set(this, "TOXIC", Number(7449408.0))?;
        u.set(this, "CENTRE_Y", Number(-31.5))?;
        u.set(this, "RADIUS", Number(21.5))?;
        u.set(
            this,
            "BODY",
            u.list(&[
                Number(-12.39),
                Number(-25.96),
                Number(-11.23),
                Number(-25.05),
                Number(-11.8),
                Number(-22.64),
                Number(-11.5),
                Number(-20.41),
                Number(-10.39),
                Number(-18.51),
                Number(-9.1),
                Number(-17.43),
                Number(-7.04),
                Number(-16.7),
                Number(-5.36),
                Number(-16.72),
                Number(-3.25),
                Number(-17.5),
                Number(-1.39),
                Number(-19.13),
                Number(-0.02),
                Number(-18.53),
                Number(1.25),
                Number(-20.64),
                Number(0.66),
                Number(-21.04),
                Number(0.61),
                Number(-21.6),
                Number(6.95),
                Number(-32.15),
                Number(6.62),
                Number(-32.47),
                Number(5.03),
                Number(-36.46),
                Number(7.3),
                Number(-40.36),
                Number(5.75),
                Number(-41.29),
                Number(1.85),
                Number(-40.02),
                Number(1.01),
                Number(-38.82),
                Number(-1.41),
                Number(-38.56),
                Number(-4.67),
                Number(-36.81),
                Number(-9.99),
                Number(-27.96),
                Number(-10.5),
                Number(-27.75),
                Number(-11.13),
                Number(-28.08),
            ]),
        )?;
        u.set(
            this,
            "HEAD",
            u.list(&[
                Number(11.52),
                Number(-45.7),
                Number(11.53),
                Number(-46.61),
                Number(11.06),
                Number(-47.24),
                Number(10.19),
                Number(-47.5),
                Number(9.46),
                Number(-47.24),
                Number(6.88),
                Number(-43.16),
                Number(6.58),
                Number(-42.07),
                Number(8.63),
                Number(-40.84),
            ]),
        )?;
        u.set(
            this,
            "LEVER",
            u.list(&[
                Number(-0.37),
                Number(-42.57),
                Number(-7.34),
                Number(-38.88),
                Number(-7.76),
                Number(-38.24),
                Number(-7.6),
                Number(-37.49),
                Number(-7.06),
                Number(-37.09),
                Number(-6.39),
                Number(-37.13),
                Number(0.31),
                Number(-40.69),
                Number(5.27),
                Number(-42.28),
                Number(5.67),
                Number(-42.69),
                Number(5.78),
                Number(-43.26),
                Number(5.41),
                Number(-43.93),
                Number(4.67),
                Number(-44.15),
            ]),
        )?;
        u.set(
            this,
            "BODY_INSIDE",
            u.list(&[
                Number(-11.08),
                Number(-26.2),
                Number(-10.61),
                Number(-25.83),
                Number(-10.54),
                Number(-25.77),
                Number(-10.48),
                Number(-25.7),
                Number(-10.42),
                Number(-25.63),
                Number(-10.37),
                Number(-25.55),
                Number(-10.32),
                Number(-25.46),
                Number(-10.29),
                Number(-25.38),
                Number(-10.26),
                Number(-25.29),
                Number(-10.24),
                Number(-25.19),
                Number(-10.23),
                Number(-25.1),
                Number(-10.23),
                Number(-25.0),
                Number(-10.24),
                Number(-24.91),
                Number(-10.26),
                Number(-24.82),
                Number(-10.78),
                Number(-22.59),
                Number(-10.53),
                Number(-20.74),
                Number(-9.62),
                Number(-19.16),
                Number(-8.59),
                Number(-18.31),
                Number(-6.87),
                Number(-17.7),
                Number(-5.54),
                Number(-17.72),
                Number(-3.77),
                Number(-18.37),
                Number(-2.05),
                Number(-19.88),
                Number(-1.97),
                Number(-19.94),
                Number(-1.89),
                Number(-19.99),
                Number(-1.81),
                Number(-20.03),
                Number(-1.72),
                Number(-20.07),
                Number(-1.63),
                Number(-20.1),
                Number(-1.54),
                Number(-20.12),
                Number(-1.44),
                Number(-20.13),
                Number(-1.35),
                Number(-20.13),
                Number(-1.26),
                Number(-20.12),
                Number(-1.16),
                Number(-20.1),
                Number(-1.07),
                Number(-20.08),
                Number(-0.98),
                Number(-20.04),
                Number(-0.43),
                Number(-19.8),
                Number(-0.08),
                Number(-20.37),
                Number(-0.12),
                Number(-20.42),
                Number(-0.18),
                Number(-20.49),
                Number(-0.23),
                Number(-20.58),
                Number(-0.27),
                Number(-20.67),
                Number(-0.3),
                Number(-20.76),
                Number(-0.32),
                Number(-20.85),
                Number(-0.34),
                Number(-20.95),
                Number(-0.39),
                Number(-21.5),
                Number(-0.39),
                Number(-21.61),
                Number(-0.39),
                Number(-21.71),
                Number(-0.37),
                Number(-21.82),
                Number(-0.34),
                Number(-21.92),
                Number(-0.3),
                Number(-22.02),
                Number(-0.25),
                Number(-22.11),
                Number(5.72),
                Number(-32.05),
                Number(5.69),
                Number(-32.1),
                Number(4.1),
                Number(-36.09),
                Number(4.07),
                Number(-36.18),
                Number(4.05),
                Number(-36.28),
                Number(4.04),
                Number(-36.38),
                Number(4.03),
                Number(-36.48),
                Number(4.04),
                Number(-36.58),
                Number(4.06),
                Number(-36.68),
                Number(4.09),
                Number(-36.78),
                Number(4.12),
                Number(-36.87),
                Number(4.17),
                Number(-36.96),
                Number(5.94),
                Number(-40.01),
                Number(5.62),
                Number(-40.2),
                Number(2.48),
                Number(-39.18),
                Number(1.83),
                Number(-38.25),
                Number(1.77),
                Number(-38.17),
                Number(1.71),
                Number(-38.1),
                Number(1.64),
                Number(-38.04),
                Number(1.56),
                Number(-37.98),
                Number(1.48),
                Number(-37.94),
                Number(1.39),
                Number(-37.9),
                Number(1.31),
                Number(-37.86),
                Number(1.21),
                Number(-37.84),
                Number(1.12),
                Number(-37.83),
                Number(-1.11),
                Number(-37.58),
                Number(-3.95),
                Number(-36.06),
                Number(-9.13),
                Number(-27.45),
                Number(-9.19),
                Number(-27.36),
                Number(-9.26),
                Number(-27.28),
                Number(-9.33),
                Number(-27.21),
                Number(-9.42),
                Number(-27.14),
                Number(-9.51),
                Number(-27.09),
                Number(-9.61),
                Number(-27.04),
                Number(-10.12),
                Number(-26.83),
                Number(-10.21),
                Number(-26.8),
                Number(-10.3),
                Number(-26.77),
                Number(-10.4),
                Number(-26.76),
                Number(-10.5),
                Number(-26.75),
                Number(-10.59),
                Number(-26.76),
                Number(-10.69),
                Number(-26.77),
                Number(-10.74),
                Number(-26.78),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let toxic = Flag(u.truth(Value::arg(args, 0)));

        u.base_init(this, "Shape", &[])?;
        let g = u.get(this, "graphics")?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
                Number(0.06),
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                u.get(u.class("survarium.controls.SmokeMark")?, "CENTRE_Y")?,
                Number(
                    (u.number(u.get(u.class("survarium.controls.SmokeMark")?, "RADIUS")?)) - (1.0),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
                Number(0.3),
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                u.get(u.class("survarium.controls.SmokeMark")?, "CENTRE_Y")?,
                u.get(u.class("survarium.controls.SmokeMark")?, "RADIUS")?,
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                u.get(u.class("survarium.controls.SmokeMark")?, "CENTRE_Y")?,
                Number(
                    (u.number(u.get(u.class("survarium.controls.SmokeMark")?, "RADIUS")?)) - (1.0),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
                Number(1.0),
            ],
        )?;
        u.send(g, "moveTo", &[Number(0.3), Number(-7.75)])?;
        u.send(
            g,
            "curveTo",
            &[Number(-4.35), Number(-7.75), Number(-8.5), Number(-9.7)],
        )?;
        u.send(g, "lineTo", &[Number(0.05), Number(-0.25)])?;
        u.send(g, "lineTo", &[Number(9.75), Number(-10.0)])?;
        u.send(
            g,
            "curveTo",
            &[Number(5.15), Number(-7.75), Number(0.3), Number(-7.75)],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            u.class("survarium.controls.SmokeMark")?,
            "fill",
            &[
                g,
                u.get(u.class("survarium.controls.SmokeMark")?, "BODY")?,
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
            ],
        )?;
        if u.truth(toxic) {
            u.send(
                u.class("survarium.controls.SmokeMark")?,
                "fill",
                &[
                    g,
                    u.get(u.class("survarium.controls.SmokeMark")?, "BODY_INSIDE")?,
                    u.get(u.class("survarium.controls.SmokeMark")?, "TOXIC")?,
                ],
            )?;
        }
        u.send(
            u.class("survarium.controls.SmokeMark")?,
            "fill",
            &[
                g,
                u.get(u.class("survarium.controls.SmokeMark")?, "HEAD")?,
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
            ],
        )?;
        u.send(
            u.class("survarium.controls.SmokeMark")?,
            "fill",
            &[
                g,
                u.get(u.class("survarium.controls.SmokeMark")?, "LEVER")?,
                u.get(u.class("survarium.controls.SmokeMark")?, "WHITE")?,
            ],
        )?;
        Ok(Undefined)
    }
}
