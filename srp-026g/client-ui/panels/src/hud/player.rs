use super::*;

pub mod kit_panel {
    use super::*;
    pub const KIT_PANEL: Panel = Panel {
        name: "survarium.player.KitPanel",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("WIDTH", Kind::Number),
            Field("HEIGHT", Kind::Number),
            Field("WEAPONS", Kind::Reference),
            Field("AMMUNITION", Kind::Reference),
            Field("CLOTHES", Kind::Reference),
            Field("CLOTHES_NAMES", Kind::Reference),
            Field("FIRST_POCKET", Kind::Int),
            Field("POSITIONS", Kind::Int),
            Field("PAD", Kind::Number),
            Field("GAP", Kind::Number),
            Field("INNER", Kind::Number),
            Field("WEAPON_HEIGHT", Kind::Number),
            Field("ROW", Kind::Number),
            Field("WEAPON_ICON", Kind::Number),
            Field("TEXT", Kind::Uint),
            Field("DIM", Kind::Uint),
            Field("COURIER", Kind::Uint),
            Method("columnWidth", column_width),
            Method("isBroken", is_broken),
        ],
        instance: &[
            Field("call", Kind::Reference),
            Field("_items", Kind::Reference),
            Field("_format", Kind::Reference),
            Field("_embed", Kind::Boolean),
            Field("_kit", Kind::Reference),
            Field("_index", Kind::Int),
            Field("_pockets", Kind::Int),
            Field("_containers", Kind::Int),
            Field("_artefacts", Kind::Reference),
            Field("_own", Kind::Int),
            Method("show", show),
            Method("hide", hide),
            Method("preview", preview),
            Method("draw", draw),
            Method("itemsBySlot", items_by_slot),
            Method("drawQuick", draw_quick),
            Method("drawWeapon", draw_weapon),
            Method("drawSlot", draw_slot),
            Method("drawFrame", draw_frame),
            Method("addIcon", add_icon),
            Method("addText", add_text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        let kit = Value::arg(args, 1);
        u.set(this, "_index", index)?;
        u.set(this, "_kit", kit)?;
        u.set(this, "_pockets", u.get(kit, "item_slots")?)?;
        u.set(this, "_containers", u.get(kit, "artifact_slots")?)?;
        u.set(this, "_artefacts", u.list(&[]))?;
        u.set(this, "_own", Number(0.0))?;
        u.set(this, "visible", Flag(true))?;
        u.send(this, "draw", &[])?;
        u.send(this, "call", &[u.text("srp_kit_preview"), u.string(index)])?;
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "visible", Flag(false))?;
        u.set(this, "_index", Number(-1.0))?;
        u.set(this, "_kit", Null)?;
        Ok(Undefined)
    }

    fn preview_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(!u.equals(id, Number(0.0))))
    }

    fn preview(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        let pockets = Number(f64::from(u.int(Value::arg(args, 1))));
        let containers = Number(f64::from(u.int(Value::arg(args, 2))));
        let own = Number(f64::from(u.int(Value::arg(args, 3))));
        let artefacts = Value::arg(args, 4);
        if !u.equals(index, u.get(this, "_index")?) {
            return Ok(Undefined);
        }
        u.set(this, "_pockets", pockets)?;
        u.set(this, "_containers", containers)?;
        u.set(this, "_own", own)?;
        u.set(
            this,
            "_artefacts",
            u.send(artefacts, "filter", &[u.bind(scope, preview_callback)])?,
        )?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        while u.compare(
            u.get(this, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(this, "removeChildAt", &[Number(0.0)])?;
        }
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(6184542.0), Number(0.8), Flag(true)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(789518.0), Number(0.88)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.player.KitPanel")?, "WIDTH")?,
                u.get(u.class("survarium.player.KitPanel")?, "HEIGHT")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        let by_slot = u.send(this, "itemsBySlot", &[])?;
        let mut y = Number(u.number(u.get(u.class("survarium.player.KitPanel")?, "PAD")?));
        let mut width = Number(
            ((u.number(u.get(u.class("survarium.player.KitPanel")?, "INNER")?))
                - (u.number(u.get(u.class("survarium.player.KitPanel")?, "GAP")?)))
                / (2.0),
        );
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.player.KitPanel")?,
                &["WEAPONS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "drawWeapon",
                &[
                    u.at(
                        by_slot,
                        u.at(u.get(u.class("survarium.player.KitPanel")?, "WEAPONS")?, i)?,
                    )?,
                    u.plus(
                        u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                        Number(
                            (u.number(i))
                                * (u.number(u.plus(
                                    width,
                                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                                ))),
                        ),
                    ),
                    y,
                    width,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        y = Number(u.number(u.plus(
            y,
            u.plus(
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_HEIGHT")?,
                u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
            ),
        )));
        width = Number(u.number(u.send(
            u.class("survarium.player.KitPanel")?,
            "columnWidth",
            &[u.path(
                u.class("survarium.player.KitPanel")?,
                &["AMMUNITION", "length"],
            )?],
        )?));
        i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.player.KitPanel")?,
                &["AMMUNITION", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "drawSlot",
                &[
                    u.at(
                        by_slot,
                        u.at(
                            u.get(u.class("survarium.player.KitPanel")?, "AMMUNITION")?,
                            i,
                        )?,
                    )?,
                    Null,
                    u.plus(
                        u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                        Number(
                            (u.number(i))
                                * (u.number(u.plus(
                                    width,
                                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                                ))),
                        ),
                    ),
                    y,
                    width,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        y = Number(u.number(u.plus(
            y,
            u.plus(
                u.get(u.class("survarium.player.KitPanel")?, "ROW")?,
                u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
            ),
        )));
        width = Number(u.number(u.send(
            u.class("survarium.player.KitPanel")?,
            "columnWidth",
            &[u.path(
                u.class("survarium.player.KitPanel")?,
                &["CLOTHES", "length"],
            )?],
        )?));
        i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.player.KitPanel")?,
                &["CLOTHES", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "drawSlot",
                &[
                    u.at(
                        by_slot,
                        u.at(u.get(u.class("survarium.player.KitPanel")?, "CLOTHES")?, i)?,
                    )?,
                    u.at(
                        u.get(u.class("survarium.player.KitPanel")?, "CLOTHES_NAMES")?,
                        i,
                    )?,
                    u.plus(
                        u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                        Number(
                            (u.number(i))
                                * (u.number(u.plus(
                                    width,
                                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                                ))),
                        ),
                    ),
                    y,
                    width,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            this,
            "drawQuick",
            &[
                by_slot,
                u.add(&[
                    y,
                    u.get(u.class("survarium.player.KitPanel")?, "ROW")?,
                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn column_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let columns = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(
            ((u.number(u.get(this, "INNER")?))
                - (((u.number(columns)) - (1.0)) * (u.number(u.get(this, "GAP")?))))
                / (u.number(columns)),
        ))
    }

    fn items_by_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut given: Value;
        let mut covered: Value;
        let mut part: Value;

        let by_slot = u.record(&[]);
        let worn = u.list(&[]);
        {
            let iteration_values = u.path(this, &["_kit", "items"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                given = u.at(iteration_values, key_of)?;
                item = u.send(u.get(this, "_items")?, "createItemData", &[given])?;
                u.set(item, "enabled", Flag(true))?;
                u.send(worn, "push", &[item])?;
                {
                    let iteration_values = u.get(item, "additionalSlots")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        covered = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                        part = u.send(item, "clone", &[])?;
                        u.set(part, "enabled", Flag(false))?;
                        u.put(by_slot, covered, part)?;
                    }
                }
            }
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(worn, "length")?, Comparison::Less) {
            u.iteration()?;
            if (!(u.truth(u.get(u.at(worn, i)?, "isStack")?)))
                || (u.compare(
                    u.get(u.at(worn, i)?, "value")?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                u.put(
                    by_slot,
                    u.get(u.at(u.path(this, &["_kit", "items"])?, i)?, "slotId")?,
                    u.at(worn, i)?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(by_slot)
    }

    fn draw_quick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let by_slot = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));

        let mut artefact: Value;
        let width = Number(u.number(u.send(
            u.class("survarium.player.KitPanel")?,
            "columnWidth",
            &[u.get(u.class("survarium.player.KitPanel")?, "POSITIONS")?],
        )?));
        let mut at = Number(0.0);
        let mut slot = Number(f64::from(
            u.int(u.get(u.class("survarium.player.KitPanel")?, "FIRST_POCKET")?),
        ));
        while u.compare(
            slot,
            u.plus(
                u.get(u.class("survarium.player.KitPanel")?, "FIRST_POCKET")?,
                u.get(u.class("survarium.player.KitPanel")?, "POSITIONS")?,
            ),
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.truth(u.at(by_slot, slot)?) {
                u.send(
                    this,
                    "drawSlot",
                    &[
                        u.at(by_slot, slot)?,
                        u.text("filter_items"),
                        u.plus(
                            u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                            Number(
                                (u.number({
                                    let prior = at;
                                    at = Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                                    prior
                                })) * (u.number(u.plus(
                                    width,
                                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                                ))),
                            ),
                        ),
                        y,
                        width,
                    ],
                )?;
            }
            slot = Number(f64::from(u.int(Number((u.number(slot)) + 1.0))));
        }
        let containers = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.get(this, "_containers")?,
                Number(
                    (u.number(u.get(u.class("survarium.player.KitPanel")?, "POSITIONS")?))
                        - (u.number(at)),
                ),
            ],
        )?)));
        let pockets = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.get(this, "_pockets")?,
                Number(
                    (u.number(u.get(u.class("survarium.player.KitPanel")?, "POSITIONS")?))
                        - (u.number(containers)),
                ),
            ],
        )?)));
        while u.compare(at, pockets, Comparison::Less) {
            u.iteration()?;
            u.send(
                this,
                "drawSlot",
                &[
                    Null,
                    u.text("filter_items"),
                    u.plus(
                        u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                        Number(
                            (u.number(at))
                                * (u.number(u.plus(
                                    width,
                                    u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                                ))),
                        ),
                    ),
                    y,
                    width,
                ],
            )?;
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        let mut i = Number(0.0);
        while u.compare(i, containers, Comparison::Less) {
            u.iteration()?;
            artefact = Null;
            if u.compare(
                i,
                u.path(this, &["_artefacts", "length"])?,
                Comparison::Less,
            ) {
                artefact = u.send(
                    u.get(this, "_items")?,
                    "createItemData",
                    &[u.record(&[("dictId", u.at(u.get(this, "_artefacts")?, i)?)])],
                )?;
                u.set(artefact, "enabled", Flag(true))?;
            }
            u.send(
                this,
                "drawSlot",
                &[
                    artefact,
                    u.text("pd_artifact"),
                    u.plus(
                        u.get(u.class("survarium.player.KitPanel")?, "PAD")?,
                        Number(
                            (u.number({
                                let prior = at;
                                at = Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                                prior
                            })) * (u.number(u.plus(
                                width,
                                u.get(u.class("survarium.player.KitPanel")?, "GAP")?,
                            ))),
                        ),
                    ),
                    y,
                    width,
                    {
                        let test = artefact;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(i, u.get(this, "_own")?, Comparison::GreaterEqual))
                        }
                    },
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn draw_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));
        u.send(
            this,
            "drawFrame",
            &[
                x,
                y,
                width,
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_HEIGHT")?,
                Flag(!item.missing()),
                Flag(false),
            ],
        )?;
        if !(u.truth(item)) {
            u.send(
                this,
                "addText",
                &[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("pd_weapon")],
                    )?,
                    x,
                    y,
                    width,
                    u.get(u.class("survarium.player.KitPanel")?, "WEAPON_HEIGHT")?,
                    Number(14.0),
                    u.get(u.class("survarium.player.KitPanel")?, "DIM")?,
                ],
            )?;
            return Ok(Undefined);
        }
        u.send(
            this,
            "addIcon",
            &[
                item,
                u.plus(x, Number(4.0)),
                y,
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_ICON")?,
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_HEIGHT")?,
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_ICON")?,
            ],
        )?;
        u.send(
            this,
            "addText",
            &[
                u.get(item, "name")?,
                u.add(&[
                    x,
                    u.get(u.class("survarium.player.KitPanel")?, "WEAPON_ICON")?,
                    Number(8.0),
                ]),
                y,
                Number(
                    ((u.number(width))
                        - (u.number(u.get(u.class("survarium.player.KitPanel")?, "WEAPON_ICON")?)))
                        - (12.0),
                ),
                u.get(u.class("survarium.player.KitPanel")?, "WEAPON_HEIGHT")?,
                Number(15.0),
                u.get(u.class("survarium.player.KitPanel")?, "TEXT")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn draw_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let width = Number(u.number(Value::arg(args, 4)));
        let courier = Flag(u.truth(args.get(5).copied().unwrap_or(Flag(false))));
        u.send(
            this,
            "drawFrame",
            &[
                x,
                y,
                width,
                u.get(u.class("survarium.player.KitPanel")?, "ROW")?,
                Flag(!item.missing()),
                courier,
            ],
        )?;
        if !(u.truth(item)) {
            if u.truth(name) {
                u.send(
                    this,
                    "addText",
                    &[
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[name],
                        )?,
                        x,
                        y,
                        width,
                        u.get(u.class("survarium.player.KitPanel")?, "ROW")?,
                        Number(12.0),
                        u.get(u.class("survarium.player.KitPanel")?, "DIM")?,
                    ],
                )?;
            }
            return Ok(Undefined);
        }
        u.send(
            this,
            "addIcon",
            &[
                item,
                x,
                y,
                width,
                if u.truth(courier) {
                    Number(
                        (u.number(u.get(u.class("survarium.player.KitPanel")?, "ROW")?)) - (10.0),
                    )
                } else {
                    u.get(u.class("survarium.player.KitPanel")?, "ROW")?
                },
            ],
        )?;
        if (u.truth(u.get(item, "isStack")?)) && (!u.equals(u.get(item, "category")?, Number(12.0)))
        {
            u.send(
                this,
                "addText",
                &[
                    u.plus(u.text("x"), u.get(item, "value")?),
                    x,
                    Number(
                        (u.number(u.plus(y, u.get(u.class("survarium.player.KitPanel")?, "ROW")?)))
                            - (20.0),
                    ),
                    Number((u.number(width)) - (2.0)),
                    Number(20.0),
                    Number(13.0),
                    u.get(u.class("survarium.player.KitPanel")?, "TEXT")?,
                    u.get(u.class("TextFormatAlign")?, "RIGHT")?,
                ],
            )?;
        }
        if u.truth(courier) {
            u.send(
                this,
                "addText",
                &[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_hud_courier")],
                    )?,
                    x,
                    Number(
                        (u.number(u.plus(y, u.get(u.class("survarium.player.KitPanel")?, "ROW")?)))
                            - (16.5),
                    ),
                    width,
                    Number(17.0),
                    Number(11.0),
                    u.get(u.class("survarium.player.KitPanel")?, "COURIER")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn draw_frame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let width = Number(u.number(Value::arg(args, 2)));
        let height = Number(u.number(Value::arg(args, 3)));
        let filled = Flag(u.truth(Value::arg(args, 4)));
        let courier = Flag(u.truth(Value::arg(args, 5)));
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[
                if u.truth(courier) {
                    Number(2.0)
                } else {
                    Number(1.0)
                },
                if u.truth(courier) {
                    u.get(u.class("survarium.player.KitPanel")?, "COURIER")?
                } else {
                    if u.truth(filled) {
                        Number(6974058.0)
                    } else {
                        Number(3355443.0)
                    }
                },
                Number(1.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[
                if u.truth(filled) {
                    Number(2500650.0)
                } else {
                    Number(0.0)
                },
                if u.truth(filled) {
                    Number(0.7)
                } else {
                    Number(0.35)
                },
            ],
        )?;
        u.send(u.get(this, "graphics")?, "drawRect", &[x, y, width, height])?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn add_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));
        let height = Number(u.number(Value::arg(args, 4)));
        let size = Number(u.number(args.get(5).copied().unwrap_or(Number(f64::NAN))));

        let icon = u.path(item, &["icon", "bitmap"])?;
        if !(u.truth(u.builtin(Builtin::IsNan, &[size])?)) {
            u.set(
                icon,
                "scaleX",
                u.set(
                    icon,
                    "scaleY",
                    Number((u.number(size)) / (u.number(u.get(icon, "width")?))),
                )?,
            )?;
        }
        u.set(
            icon,
            "x",
            u.plus(
                x,
                Number(((u.number(width)) - (u.number(u.get(icon, "width")?))) / (2.0)),
            ),
        )?;
        u.set(
            icon,
            "y",
            u.plus(
                y,
                Number(((u.number(height)) - (u.number(u.get(icon, "height")?))) / (2.0)),
            ),
        )?;
        u.set(
            icon,
            "alpha",
            if u.truth(u.get(item, "enabled")?) {
                Number(1.0)
            } else {
                Number(0.35)
            },
        )?;
        u.send(this, "addChild", &[icon])?;
        Ok(Undefined)
    }

    fn add_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));
        let height = Number(u.number(Value::arg(args, 4)));
        let mut size = Number(f64::from(u.int(Value::arg(args, 5))));
        let colour = Number(f64::from(u.int(Value::arg(args, 6)) as u32));
        let align = u.coerce(
            args.get(7).copied().unwrap_or(u.text("center")),
            Kind::String,
        );

        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "embedFonts", u.get(this, "_embed")?)?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "multiline", Flag(true))?;
        u.set(field, "wordWrap", Flag(true))?;
        u.set(field, "width", width)?;
        loop {
            u.iteration()?;
            u.set(u.get(this, "_format")?, "size", size)?;
            u.set(u.get(this, "_format")?, "color", colour)?;
            u.set(u.get(this, "_format")?, "align", align)?;
            u.set(field, "defaultTextFormat", u.get(this, "_format")?)?;
            u.set(field, "text", text)?;
            u.send(field, "setTextFormat", &[u.get(this, "_format")?])?;
            if !(((u.compare(
                u.get(field, "textHeight")?,
                Number((u.number(height)) - (2.0)),
                Comparison::Greater,
            )) || (u.truth(u.send(
                u.class("survarium.player.KitPanel")?,
                "isBroken",
                &[field],
            )?)))
                && (u.compare(
                    {
                        size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
                        size
                    },
                    Number(7.0),
                    Comparison::Greater,
                )))
            {
                break;
            }
        }
        u.set(
            field,
            "height",
            u.plus(u.get(field, "textHeight")?, Number(5.0)),
        )?;
        u.set(field, "x", x)?;
        u.set(
            field,
            "y",
            u.plus(
                y,
                Number(((u.number(height)) - (u.number(u.get(field, "height")?))) / (2.0)),
            ),
        )?;
        u.send(this, "addChild", &[field])?;
        Ok(Undefined)
    }

    fn is_broken(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);

        let mut end: Value;
        let mut line = Number(f64::from(u.int(Number(1.0))));
        while u.compare(line, u.get(field, "numLines")?, Comparison::Less) {
            u.iteration()?;
            end = u.coerce(
                u.send(
                    u.get(field, "text")?,
                    "charAt",
                    &[Number(
                        (u.number(u.send(field, "getLineOffset", &[line])?)) - (1.0),
                    )],
                )?,
                Kind::String,
            );
            if (!u.equals(end, u.text(" "))) && (!u.equals(end, u.text("-"))) {
                return Ok(Flag(true));
            }
            line = Number(f64::from(u.int(Number((u.number(line)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(632.0))?;
        u.set(this, "HEIGHT", Number(252.0))?;
        u.set(this, "WEAPONS", u.list(&[Number(7.0), Number(10.0)]))?;
        u.set(
            this,
            "AMMUNITION",
            u.list(&[
                Number(8.0),
                Number(9.0),
                Number(11.0),
                Number(12.0),
                Number(19.0),
                Number(20.0),
                Number(21.0),
                Number(22.0),
            ]),
        )?;
        u.set(
            this,
            "CLOTHES",
            u.list(&[
                Number(0.0),
                Number(1.0),
                Number(2.0),
                Number(3.0),
                Number(5.0),
                Number(4.0),
                Number(6.0),
            ]),
        )?;
        u.set(
            this,
            "CLOTHES_NAMES",
            u.list(&[
                u.text("pd_head"),
                u.text("pd_mask"),
                u.text("pd_torso"),
                u.text("pd_back"),
                u.text("pd_hands"),
                u.text("pd_legs"),
                u.text("pd_foot"),
            ]),
        )?;
        u.set(this, "FIRST_POCKET", Number(13.0))?;
        u.set(this, "POSITIONS", Number(6.0))?;
        u.set(this, "PAD", Number(10.0))?;
        u.set(this, "GAP", Number(4.0))?;
        u.set(
            this,
            "INNER",
            Number((u.number(u.get(this, "WIDTH")?)) - ((2.0) * (u.number(u.get(this, "PAD")?)))),
        )?;
        u.set(this, "WEAPON_HEIGHT", Number(76.0))?;
        u.set(this, "ROW", Number(48.0))?;
        u.set(this, "WEAPON_ICON", Number(150.0))?;
        u.set(this, "TEXT", Number(14211288.0))?;
        u.set(this, "DIM", Number(8158332.0))?;
        u.set(this, "COURIER", Number(15909424.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);

        u.set(this, "call", u.get(u.class("ExternalInterface")?, "call")?)?;
        u.set(this, "_index", Number(-1.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_items", items)?;
        u.construct(
            u.class("survarium.data.IconContainer")?,
            &[
                u.text("weapons"),
                Number(128.0),
                Number(62.0),
                u.construct(u.class("KitWeaponIcons")?, &[])?,
                Flag(true),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Flag(false),
            ],
        )?;
        u.construct(
            u.class("survarium.data.IconContainer")?,
            &[
                u.text("equipment"),
                Number(86.0),
                Number(42.0),
                u.construct(u.class("KitEquipmentIcons")?, &[])?,
                Flag(true),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Flag(false),
            ],
        )?;
        u.construct(
            u.class("survarium.data.IconContainer")?,
            &[
                u.text("consumables"),
                Number(86.0),
                Number(42.0),
                u.construct(u.class("KitItemIcons")?, &[])?,
                Flag(true),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Flag(false),
            ],
        )?;
        let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
        u.set(this, "_embed", u.get(source, "embedFonts")?)?;
        u.set(this, "_format", u.get(source, "defaultTextFormat")?)?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod profile_selector {
    use super::*;
    pub const PROFILE_SELECTOR: Panel = Panel {
        name: "survarium.player.ProfileSelector",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("local", Kind::Boolean),
            Field("tabPage", Kind::Reference),
            Field("selectedTabGlow", Kind::Reference),
            Field("_profiles", Kind::Reference),
            Field("_selectedProfile", Kind::Uint),
            Method("factionName", faction_name),
            Read("faction", get_faction),
            Read("factionId", get_faction_id),
            Method("getSelectedProfileData", get_selected_profile_data),
            Method("getProfileData", get_profile_data),
            Method("selectProfile", select_profile),
            Method("pickByKey", pick_by_key),
            Method("updateTabGlow", update_tab_glow),
            Method("setupProfiles", setup_profiles),
            Method("acceptCreateProfie", accept_create_profie),
            Method("onProfileSelected", on_profile_selected),
        ],
        start: None,
        create: Some(build),
    };

    fn faction_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let faction = Number(f64::from(u.int(u.send(
            u.class("survarium.modes.WarFaction")?,
            "ofKitName",
            &[name],
        )?)));
        Ok(u.coerce(
            if !u.equals(faction, Number(0.0)) {
                u.send(u.class("survarium.modes.WarFaction")?, "name", &[faction])?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn get_faction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if (u.truth(u.get(this, "_profiles")?))
                && (u.truth(u.path(this, &["_profiles", "length"])?))
            {
                u.send(
                    this,
                    "factionName",
                    &[u.get(u.at(u.get(this, "_profiles")?, Number(0.0))?, "name")?],
                )?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn get_faction_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if (u.truth(u.get(this, "_profiles")?))
                && (u.truth(u.path(this, &["_profiles", "length"])?))
            {
                u.send(
                    u.class("survarium.modes.WarFaction")?,
                    "ofKitName",
                    &[u.get(u.at(u.get(this, "_profiles")?, Number(0.0))?, "name")?],
                )?
            } else {
                Number(0.0)
            },
        ))))
    }

    fn get_selected_profile_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.at(u.get(this, "_profiles")?, u.get(this, "_selectedProfile")?)
    }

    fn get_profile_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.at(u.get(this, "_profiles")?, value)
    }

    fn select_profile(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_selectedProfile", value)?;
        u.send(
            u.get(this, "tabPage")?,
            "removeEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onProfileSelected")?],
        )?;
        if !u.equals(u.path(this, &["tabPage", "selectedIndex"])?, value) {
            u.set(u.get(this, "tabPage")?, "selectedIndex", value)?;
            u.send(u.get(this, "tabPage")?, "validateNow", &[])?;
        }
        u.send(
            u.get(this, "tabPage")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onProfileSelected")?],
        )?;
        u.send(this, "updateTabGlow", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("profileSelected")])?],
        )?;
        Ok(Undefined)
    }

    fn pick_by_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if ((u.compare(
            index,
            u.path(this, &["_profiles", "length"])?,
            Comparison::GreaterEqual,
        )) || (!(u.truth(u.get(u.at(u.get(this, "_profiles")?, index)?, "enabled")?))))
            || (u.equals(index, u.path(this, &["tabPage", "selectedIndex"])?))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "tabPage")?, "selectedIndex", index)?;
        u.send(u.get(this, "tabPage")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn update_tab_glow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "selectedTabGlow")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "selectedTabGlow")?,
            "x",
            Number(
                (u.number(u.plus(
                    u.path(this, &["tabPage", "x"])?,
                    Number(
                        (u.number(u.path(this, &["tabPage", "selectedIndex"])?))
                            * (u.number(u.path(this, &["tabPage", "buttonWidth"])?)),
                    ),
                ))) - (51.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn setup_profiles(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Value::arg(args, 0);

        let mut side: Value;
        let mut profile_name: Value;
        u.set(this, "_profiles", p)?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_profiles", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(u.get(this, "_profiles")?, i)?, "index", i)?;
            if u.equals(
                u.get(u.at(u.get(this, "_profiles")?, i)?, "state")?,
                Number(2.0),
            ) {
                u.set(
                    u.at(u.get(this, "_profiles")?, i)?,
                    "label",
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[
                            u.send(
                                u.class("survarium.Util")?,
                                "escapeHtml",
                                &[u.get(u.at(u.get(this, "_profiles")?, i)?, "name")?],
                            )?,
                            u.text("highlight"),
                        ],
                    )?,
                )?;
                u.set(
                    u.at(u.get(this, "_profiles")?, i)?,
                    "levelLabel",
                    u.text(""),
                )?;
                u.set(
                    u.at(u.get(this, "_profiles")?, i)?,
                    "tipText",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("premium_profile_hint")],
                    )?,
                )?;
            } else {
                side = u.coerce(
                    u.send(
                        this,
                        "factionName",
                        &[u.get(u.at(u.get(this, "_profiles")?, i)?, "name")?],
                    )?,
                    Kind::String,
                );
                if (u.truth(side))
                    && (u.equals(u.path(this, &["_profiles", "length"])?, Number(2.0)))
                {
                    u.set(
                        u.at(u.get(this, "_profiles")?, i)?,
                        "levelLabel",
                        u.text(""),
                    )?;
                    profile_name = u.coerce(
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[if u.equals(i, Number(0.0)) {
                                u.text("st_srp_hud_faction_wars_attack")
                            } else {
                                u.text("st_srp_hud_faction_wars_support")
                            }],
                        )?,
                        Kind::String,
                    );
                } else {
                    u.set(
                        u.at(u.get(this, "_profiles")?, i)?,
                        "levelLabel",
                        if u.equals(
                            u.get(u.at(u.get(this, "_profiles")?, i)?, "state")?,
                            Number(1.0),
                        ) {
                            u.text("")
                        } else {
                            u.add(&[
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("clan_players_level_label")],
                                )?,
                                u.text(" "),
                                u.send(
                                    u.send(
                                        u.class("survarium.Util")?,
                                        "equipmentLevel",
                                        &[u.get(u.at(u.get(this, "_profiles")?, i)?, "level")?],
                                    )?,
                                    "toString",
                                    &[],
                                )?,
                            ])
                        },
                    )?;
                    profile_name = u.coerce(
                        if u.truth(side) {
                            u.add(&[side, u.text(" "), u.plus(i, Number(1.0))])
                        } else {
                            u.get(u.at(u.get(this, "_profiles")?, i)?, "name")?
                        },
                        Kind::String,
                    );
                }
                u.set(
                    u.at(u.get(this, "_profiles")?, i)?,
                    "label",
                    u.add(&[
                        u.text("«"),
                        u.send(u.class("survarium.Util")?, "escapeHtml", &[profile_name])?,
                        u.text("»"),
                    ]),
                )?;
                if (u.equals(
                    u.get(u.at(u.get(this, "_profiles")?, i)?, "state")?,
                    Number(1.0),
                )) && (u.truth(u.get(u.at(u.get(this, "_profiles")?, i)?, "hint_text")?))
                {
                    u.set(
                        u.at(u.get(this, "_profiles")?, i)?,
                        "tipText",
                        u.get(u.at(u.get(this, "_profiles")?, i)?, "hint_text")?,
                    )?;
                } else {
                    u.set(
                        u.at(u.get(this, "_profiles")?, i)?,
                        "tipText",
                        u.add(&[
                            u.get(u.at(u.get(this, "_profiles")?, i)?, "label")?,
                            u.text("\x0a"),
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[
                                    u.add(&[
                                        u.send(
                                            u.class("survarium.data.LocalizationData")?,
                                            "getName",
                                            &[u.text("player_equipment_level")],
                                        )?,
                                        u.text(" "),
                                        u.send(
                                            u.send(
                                                u.class("survarium.Util")?,
                                                "equipmentLevel",
                                                &[u.get(
                                                    u.at(u.get(this, "_profiles")?, i)?,
                                                    "level",
                                                )?],
                                            )?,
                                            "toString",
                                            &[],
                                        )?,
                                    ]),
                                    u.text("highlight"),
                                ],
                            )?,
                        ]),
                    )?;
                }
            }
            u.set(
                u.at(u.get(this, "_profiles")?, i)?,
                "editable",
                u.get(this, "local")?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(
            u.get(this, "tabPage")?,
            "removeEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onProfileSelected")?],
        )?;
        u.set(
            u.get(this, "tabPage")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_profiles")?],
            )?,
        )?;
        u.send(u.get(this, "tabPage")?, "validateNow", &[])?;
        u.send(
            u.get(this, "tabPage")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onProfileSelected")?],
        )?;
        Ok(Undefined)
    }

    fn accept_create_profie(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_profile_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.path(this, &["tabPage", "selectedIndex"])?, Number(-1.0)) {
            u.set(
                this,
                "_selectedProfile",
                u.path(this, &["tabPage", "selectedIndex"])?,
            )?;
            if u.truth(u.get(this, "local")?) {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[
                        u.text("profile_changed"),
                        u.path(this, &["tabPage", "selectedIndex"])?,
                    ],
                )?;
            }
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("profileSelected")])?],
            )?;
        }
        u.send(this, "updateTabGlow", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "local", Flag(true))?;
        u.set(this, "_profiles", u.list(&[]))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(u.get(this, "selectedTabGlow")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "selectedTabGlow")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}
