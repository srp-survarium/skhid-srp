use super::*;

pub mod ammo_details {
    use super::*;
    pub const AMMO_DETAILS: Panel = Panel {
        name: "survarium.item.AmmoDetails",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("BONUS", Kind::String),
            Field("ROWS", Kind::Reference),
            Method("read", read),
            Method("text", text),
        ],
        instance: &[
            Field("values", Kind::Reference),
            Method("has", has),
            Method("rows", rows),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn read(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut prop: Value;
        let mut n: Value;
        if ((item.missing())
            || (!u.equals(
                u.send(
                    u.class("survarium.item.ItemFactory")?,
                    "getCategory",
                    &[u.get(item, "category")?],
                )?,
                Number(5.0),
            )))
            || (!(u.is(u.get(item, "properties")?, u.class("Array")?)))
        {
            return Ok(Null);
        }
        let data = u.record(&[]);
        {
            let iteration_values = u.get(item, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                n = Number(u.number(u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "value",
                    &[prop],
                )?));
                if u.truth(u.builtin(Builtin::IsFinite, &[n])?) {
                    u.put(data, u.get(prop, "prop_id")?, n)?;
                }
            }
        }
        u.construct(u.class("survarium.item.AmmoDetails")?, &[data])
    }

    fn has(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.at(u.get(this, "values")?, id)? != Undefined))
    }

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        let unit = u.coerce(Value::arg(args, 1), Kind::String);

        if u.equals(unit, u.get(this, "BONUS")?) {
            return Ok(u.coerce(
                u.send(u.class("survarium.Util")?, "signedPercent", &[n])?,
                Kind::String,
            ));
        }
        let number = u.coerce(
            u.send(u.class("survarium.Util")?, "fixed", &[n, Number(2.0)])?,
            Kind::String,
        );
        Ok(u.coerce(
            if unit.missing() {
                number
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[unit, number],
                )?
            },
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let other = args.get(1).copied().unwrap_or(Null);

        let mut row: Value;
        let mut id: Value;
        let mut label: Value;
        let mut n: Value;
        let names = u.send(
            u.class("survarium.data.PropertiesDescriptor")?,
            "getPropertiesDescriptor",
            &[u.text("properties")],
        )?;
        let result = u.list(&[u.record(&[
            ("kind", u.text("heading")),
            (
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_ammo_stats")],
                )?,
            ),
        ])]);
        {
            let iteration_values = u.get(u.class("survarium.item.AmmoDetails")?, "ROWS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                id = Number(f64::from(u.int(u.at(row, Number(0.0))?)));
                label = u.coerce(
                    u.get(u.send(names, "getPropertyDescription", &[id])?, "prop_name")?,
                    Kind::String,
                );
                if !(u.truth(u.send(this, "has", &[id])?)) {
                    if (!other.missing()) && (u.truth(u.send(other, "has", &[id])?)) {
                        u.send(
                            result,
                            "push",
                            &[u.record(&[
                                ("kind", u.text("stat")),
                                ("id", id),
                                ("label", label),
                                ("value", u.text("–")),
                                ("comparison", u.record(&[("kind", u.text("neutral"))])),
                            ])],
                        )?;
                    }
                    continue;
                }
                n = Number(u.number(u.at(u.get(this, "values")?, id)?));
                u.send(
                    result,
                    "push",
                    &[u.record(&[
                        ("kind", u.text("stat")),
                        ("id", id),
                        ("label", label),
                        (
                            "value",
                            u.send(
                                u.class("survarium.item.AmmoDetails")?,
                                "text",
                                &[n, u.at(row, Number(1.0))?],
                            )?,
                        ),
                        (
                            "comparison",
                            if u.equals(u.at(row, Number(2.0))?, u.text("neutral")) {
                                u.record(&[("kind", u.text("neutral"))])
                            } else {
                                u.record(&[("kind", u.at(row, Number(2.0))?), ("value", n)])
                            },
                        ),
                    ])],
                )?;
            }
        }
        Ok(result)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BONUS", u.text("bonus"))?;
        u.set(
            this,
            "ROWS",
            u.list(&[
                u.list(&[
                    Number(21.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[
                    Number(22.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[Number(163.0), u.text("st_srp_unit_mps"), u.text("higher")]),
                u.list(&[
                    Number(164.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[
                    Number(204.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[
                    Number(205.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[
                    Number(176.0),
                    u.text("st_srp_unit_percent"),
                    u.text("higher"),
                ]),
                u.list(&[Number(165.0), Null, u.text("neutral")]),
                u.list(&[Number(192.0), u.get(this, "BONUS")?, u.text("higher")]),
                u.list(&[Number(191.0), u.get(this, "BONUS")?, u.text("higher")]),
                u.list(&[Number(16.0), Null, u.text("higher")]),
                u.list(&[Number(15.0), u.text("st_srp_unit_kg"), u.text("lower")]),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.base_init(this, "Object", &[])?;
        u.set(this, "values", data)?;
        Ok(Undefined)
    }
}

pub mod armour_set {
    use super::*;
    pub const ARMOUR_SET: Panel = Panel {
        name: "survarium.item.ArmourSet",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("of", of),
            Method("whole", whole),
            Method("covers", covers),
            Field("POINTS_TEXTS", Kind::Reference),
        ],
        instance: &[
            Field("_key", Kind::String),
            Read("key", get_key),
            Read("pieces", get_pieces),
            Method("missing", missing),
            Read("skillPoints", get_skill_points),
            Read("hasBonus", get_has_bonus),
            Read("lines", get_lines),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let key = u.coerce(
            u.at(
                u.get(u.class("survarium.data.ArmourSets")?, "set")?,
                u.string(dict_id),
            )?,
            Kind::String,
        );
        Ok(if key.missing() {
            Null
        } else {
            u.construct(u.class("survarium.item.ArmourSet")?, &[key])?
        })
    }

    fn whole(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let worn = Value::arg(args, 0);
        let mut dict_id: Value;
        let mut set: Value;
        {
            let iteration_values = worn;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dict_id = u.at(iteration_values, key_of)?;
                set = u.send(this, "of", &[Number(f64::from(u.int(dict_id) as u32))])?;
                if (!set.missing())
                    && (u.equals(
                        u.get(u.send(set, "missing", &[worn])?, "length")?,
                        Number(0.0),
                    ))
                {
                    return Ok(set);
                }
            }
        }
        Ok(Null)
    }

    fn covers(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut slot: Value;
        let cells = u.at(
            u.get(u.class("survarium.data.ArmourSets")?, "covers")?,
            u.string(dict_id),
        )?;
        let slots = u.list(&[]);
        {
            let iteration_values = if (cells.missing()) || (u.equals(cells, u.text(""))) {
                u.list(&[])
            } else {
                u.send(u.string(cells), "split", &[u.text(" ")])?
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(slots, "push", &[Number(f64::from(u.int(slot)))])?;
            }
        }
        Ok(slots)
    }

    fn get_key(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_key")?, Kind::String))
    }

    fn get_pieces(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut id: Value;
        let ids = u.list(&[]);
        {
            let iteration_values = u.send(
                u.string(u.at(
                    u.get(u.class("survarium.data.Sets")?, "pieces")?,
                    u.get(this, "_key")?,
                )?),
                "split",
                &[u.text(" ")],
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(ids, "push", &[Number(f64::from(u.int(id) as u32))])?;
            }
        }
        Ok(ids)
    }

    fn missing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let worn = Value::arg(args, 0);

        let mut dict_id: Value;
        let mut covered: Value;

        let mut piece: Value;
        let has = u.record(&[]);
        {
            let iteration_values = worn;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dict_id = u.at(iteration_values, key_of)?;
                if u.equals(
                    u.at(
                        u.get(u.class("survarium.data.ArmourSets")?, "set")?,
                        u.string(dict_id),
                    )?,
                    u.get(this, "_key")?,
                ) {
                    u.put(
                        has,
                        u.at(
                            u.get(u.class("survarium.data.ArmourSets")?, "slot")?,
                            u.string(dict_id),
                        )?,
                        Flag(true),
                    )?;
                    {
                        let iteration_values = u.send(
                            u.class("survarium.item.ArmourSet")?,
                            "covers",
                            &[Number(f64::from(u.int(dict_id) as u32))],
                        )?;
                        for key_of in u.keys(iteration_values)? {
                            u.iteration()?;
                            covered = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                            u.put(has, u.string(covered), Flag(true))?;
                        }
                    }
                }
            }
        }
        let lacks = u.list(&[]);
        {
            let iteration_values = u.get(this, "pieces")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                piece = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                if !(u.truth(u.at(
                    has,
                    u.at(
                        u.get(u.class("survarium.data.ArmourSets")?, "slot")?,
                        u.string(piece),
                    )?,
                )?)) {
                    u.send(lacks, "push", &[piece])?;
                }
            }
        }
        Ok(lacks)
    }

    fn get_skill_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let points = Number(f64::from(u.int(Number(f64::from(u.int(u.at(
            u.get(u.class("survarium.data.Sets")?, "points")?,
            u.get(this, "_key")?,
        )?))))));
        let tree = Number(f64::from(u.int(Number(f64::from(u.int(u.at(
            u.get(u.class("survarium.data.Sets")?, "tree")?,
            u.get(this, "_key")?,
        )?))))));
        Ok(if u.compare(points, Number(0.0), Comparison::Greater) {
            u.record(&[
                ("tree", tree),
                ("points", points),
                (
                    "text",
                    u.at(
                        u.get(u.class("survarium.item.ArmourSet")?, "POINTS_TEXTS")?,
                        tree,
                    )?,
                ),
            ])
        } else {
            Null
        })
    }

    fn get_has_bonus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                u.path(this, &["lines", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ));
            if u.truth(test) {
                test
            } else {
                Flag(!u.get(this, "skillPoints")?.missing())
            }
        })))
    }

    fn get_lines(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let lines = u.list(&[]);
        {
            let iteration_values = u.get(u.class("survarium.data.SetBonusLines")?, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.equals(u.get(row, "set")?, u.get(this, "_key")?) {
                    u.send(
                        lines,
                        "push",
                        &[u.record(&[
                            ("icon", u.get(row, "icon")?),
                            ("prop", u.get(row, "prop")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[u.record(&[("prop_value", u.get(row, "value")?)])],
                                )?,
                            ),
                            ("index", u.get(row, "index")?),
                            ("add", Number(u.number(u.get(row, "add")?))),
                        ])],
                    )?;
                }
            }
        }
        Ok(lines)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "POINTS_TEXTS",
            u.record(&[
                ("3", u.text("st_srp_skill_points_survival")),
                ("4", u.text("st_srp_skill_points_technical")),
                ("5", u.text("st_srp_skill_points_anomalies")),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_key", key)?;
        Ok(Undefined)
    }
}

pub mod inventory_item {
    use super::*;
    pub const INVENTORY_ITEM: Panel = Panel {
        name: "survarium.item.InventoryItem",
        base: "survarium.controls.ListDragSlot",
        interfaces: &["survarium.interfaces.IInventoryItemRenderer"],
        shared: &[Method("shopLocked", shop_locked)],
        instance: &[
            Field("itemRenderer", Kind::Reference),
            Field("glow", Kind::Reference),
            Field("lockedText", Kind::Reference),
            Field("_isBundle", Kind::Boolean),
            Field("_startTime", Kind::Uint),
            Field("_mouseDown", Kind::Int),
            Field("_renamePress", Kind::Boolean),
            Read("data", get_data),
            Write("data", set_data),
            Write("y", set_y),
            Method("setData", set_data_2),
            Method("startItemDrag", start_item_drag),
            Method("hover", hover),
            Method("hideContent", hide_content),
            Method("initDrag", init_drag),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("handleDragEndEvent", handle_drag_end_event),
            Method("handleDropEvent", handle_drop_event),
            Method("configUI", config_ui),
            Method("cleanupDragListeners", cleanup_drag_listeners),
            Method("toString", to_string),
            Method("handleMouseDown", handle_mouse_down),
            Method("handleMouseMove", handle_mouse_move),
            Method("handleMouseUp", handle_mouse_up),
            Method("onRename", on_rename),
            Method("updateGlow", update_glow),
            Method("removeGlow", remove_glow),
            Method("updateSlot", update_slot),
            Method("updateSlotState", update_slot_state),
            Method("getStatePrefix", get_state_prefix),
            Method("setState", set_state),
            Method("handleDragEnabling", handle_drag_enabling),
            Method("draw", draw),
        ],
        start: None,
        create: None,
    };

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "survarium.controls.ListDragSlot", "y", value)?;
        u.send(this, "updateGlow", &[])?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "data", data)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "_descriptor", u.path(this, &["_data", "descriptor"])?)?;
            u.set(
                this,
                "_isBundle",
                Flag(u.equals(u.path(this, &["_data", "descriptor"])?, Number(300.0))),
            )?;
        }
        u.send(this, "setState", &[u.get(this, "_state")?])?;
        Ok(Undefined)
    }

    fn start_item_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let drag_start_event = u.construct(
            u.class("scaleform.clik.events.DragEvent")?,
            &[
                u.text("dragStart"),
                u.get(this, "_data")?,
                this,
                Null,
                u.get(this, "_content")?,
            ],
        )?;
        u.send(this, "dispatchEvent", &[drag_start_event])?;
        u.send(this, "handleDragStartEvent", &[drag_start_event])?;
        Ok(Undefined)
    }

    fn hover(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(args.first().copied().unwrap_or(Flag(true))));
        if u.truth(u.get(this, "_selected")?) {
            return Ok(Undefined);
        }
        if u.equals(value, Flag(true)) {
            u.send(this, "setState", &[u.text("over")])?;
        } else if u.equals(u.get(this, "_state")?, u.text("over")) {
            u.send(this, "setState", &[u.text("out")])?;
        }
        Ok(Undefined)
    }

    fn hide_content(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let hide = Flag(u.truth(Value::arg(args, 0)));
        let full = Flag(u.truth(Value::arg(args, 1)));

        _ = Number(u.number(if u.truth(full) {
            Number(0.0)
        } else {
            if u.truth(hide) {
                Number(0.5)
            } else {
                Number(1.0)
            }
        }));
        Ok(Undefined)
    }

    fn init_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) || (!(u.truth(u.get(this, "enabled")?)))
        {
            return Ok(Undefined);
        }
        if !u.get(this, "data")?.missing() {
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "handleMouseMove")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(this, "_mouseDownX", u.get(this, "mouseX")?)?;
            u.set(this, "_mouseDownY", u.get(this, "mouseY")?)?;
        }
        Ok(Undefined)
    }

    fn handle_drag_start_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("handle_drag_start"),
                if u.truth(u.get(this, "_data")?) {
                    u.path(this, &["_data", "dictId"])?
                } else {
                    Number(0.0)
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_drag_end_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (!(u.truth(u.get(e, "dropTarget")?)))
            || (u.is(
                u.get(e, "dropTarget")?,
                u.class("survarium.item.InventoryItem")?,
            ))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("handle_drag_end"),
                    if u.truth(u.get(this, "_data")?) {
                        u.path(this, &["_data", "dictId"])?
                    } else {
                        Number(0.0)
                    },
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_drop_event(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ListDragSlot", "configUI", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "handleMouseUp")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "handleMouseUp")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "buttonMode", Flag(true))?;
        u.set(this, "doubleClickEnabled", Flag(true))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "dragEnabled", Flag(true))?;
        u.set(u.get(this, "glow")?, "mouseChildren", Flag(false))?;
        u.set(u.get(this, "glow")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "lockedText")?, "mouseEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn cleanup_drag_listeners(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "stage")?) {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "handleMouseMove")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_mouseDownX", Undefined)?;
        u.set(this, "_mouseDownY", Undefined)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[InventoryItem "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn handle_mouse_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_button_event: Value;
        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        let btn_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "buttonIdx")?
        }) as u32));
        u.set(
            this,
            "_mouseDown",
            Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    | u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_idx) as u32),
                    ))),
            )),
        )?;
        u.set(this, "_renamePress", {
            let test = Flag(u.equals(btn_idx, Number(0.0)));
            if !u.truth(test) {
                test
            } else {
                u.send(this, "onRename", &[event])?
            }
        })?;
        if u.truth(u.get(this, "_renamePress")?) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "enabled")?) {
            u.send(this, "setState", &[u.text("down")])?;
            u.send(this, "initDrag", &[])?;
            sf_button_event = u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[
                    u.text("buttonPress"),
                    Flag(true),
                    Flag(false),
                    mouse_idx,
                    btn_idx,
                    Flag(false),
                    Flag(false),
                ],
            )?;
            u.send(this, "dispatchEvent", &[sf_button_event])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let drag_start_event: Value;
        if (((u.compare(
            u.get(this, "mouseX")?,
            u.plus(u.get(this, "_mouseDownX")?, Number(3.0)),
            Comparison::Greater,
        )) || (u.compare(
            u.get(this, "mouseX")?,
            Number((u.number(u.get(this, "_mouseDownX")?)) - (3.0)),
            Comparison::Less,
        ))) || (u.compare(
            u.get(this, "mouseY")?,
            u.plus(u.get(this, "_mouseDownY")?, Number(3.0)),
            Comparison::Greater,
        ))) || (u.compare(
            u.get(this, "mouseY")?,
            Number((u.number(u.get(this, "_mouseDownY")?)) - (3.0)),
            Comparison::Less,
        )) {
            u.send(this, "cleanupDragListeners", &[])?;
            if !(u.truth(u.get(this, "dragEnabled")?)) {
                return Ok(Undefined);
            }
            drag_start_event = u.construct(
                u.class("scaleform.clik.events.DragEvent")?,
                &[
                    u.text("dragStart"),
                    u.get(this, "_data")?,
                    this,
                    Null,
                    u.get(this, "_content")?,
                ],
            )?;
            u.send(this, "dispatchEvent", &[drag_start_event])?;
            u.send(this, "handleDragStartEvent", &[drag_start_event])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_renamePress")?) {
            if u.equals(
                u.get(event, "type")?,
                u.get(u.class("MouseEvent")?, "CLICK")?,
            ) {
                u.set(this, "_renamePress", Flag(false))?;
                u.set(this, "_mouseDown", Number(0.0))?;
                if u.truth(u.send(this, "onRename", &[event])?) {
                    u.send(
                        this,
                        "dispatchEvent",
                        &[u.construct(u.class("Event")?, &[u.text("itemRename"), Flag(true)])?],
                    )?;
                }
            }
            return Ok(Undefined);
        }
        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        let btn_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "buttonIdx")?
        }) as u32));
        u.set(
            this,
            "_mouseDown",
            Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    ^ u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_idx) as u32),
                    ))),
            )),
        )?;
        u.send(this, "setState", &[u.text("release")])?;
        u.send(this, "cleanupDragListeners", &[])?;
        let sf_button_event = u.construct(
            u.class("scaleform.clik.events.ButtonEvent")?,
            &[
                u.text("buttonClick"),
                Flag(true),
                Flag(false),
                mouse_idx,
                btn_idx,
                Flag(false),
                Flag(false),
            ],
        )?;
        u.send(this, "dispatchEvent", &[sf_button_event])?;
        Ok(Undefined)
    }

    fn on_rename(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let renderer = u.cast(
            u.get(this, "itemRenderer")?,
            u.class("survarium.item.ItemRendererInv")?,
        );
        Ok(Flag(u.truth({
            let test = Flag(!renderer.missing());
            if !u.truth(test) {
                test
            } else {
                u.send(
                    renderer,
                    "renameHit",
                    &[u.get(event, "stageX")?, u.get(event, "stageY")?],
                )?
            }
        })))
    }

    fn update_glow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mask: Value;
        let scale: Value;
        if (u.truth(u.get(this, "parent")?))
            && (u.truth(u.path(this, &["parent", "parent", "mask"])?))
        {
            if (u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "isNew"])?)) {
                mask = u.cast(
                    u.path(this, &["parent", "parent", "mask"])?,
                    u.class("Sprite")?,
                );
                scale = Number(u.number(u.path(this, &["parent", "parent", "scaleY"])?));
                if u.compare(
                    u.get(this, "y")?,
                    Number((u.number(u.get(mask, "height")?)) * (u.number(scale))),
                    Comparison::Less,
                ) && (((u.truth(u.get(this, "glow")?))
                    && (u.equals(u.path(this, &["glow", "currentFrame"])?, Number(1.0))))
                    || (u.equals(
                        u.path(this, &["glow", "currentFrame"])?,
                        u.path(this, &["glow", "totalFrames"])?,
                    )))
                {
                    u.send(u.get(this, "glow")?, "gotoAndPlay", &[Number(2.0)])?;
                }
                if u.compare(
                    Number((u.number(u.plus(u.get(this, "y")?, u.get(this, "height")?))) - (5.0)),
                    Number((u.number(u.get(mask, "height")?)) * (u.number(scale))),
                    Comparison::Less,
                ) {
                    u.set(u.get(this, "_data")?, "isNew", Flag(false))?;
                    u.set(u.get(this, "_data")?, "showed", Flag(true))?;
                    u.send(
                        this,
                        "dispatchEvent",
                        &[u.construct(
                            u.class("Event")?,
                            &[u.text("newItemsCountChanged"), Flag(true)],
                        )?],
                    )?;
                }
            } else if ((((u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
                && (u.truth(u.get(this, "glow")?)))
                && (u.truth(u.get(this, "_data")?)))
                && (!u.equals(u.path(this, &["glow", "currentFrame"])?, Number(1.0))))
                && (!(u.truth(u.path(this, &["_data", "showed"])?)))
            {
                u.send(u.get(this, "glow")?, "gotoAndStop", &[Number(1.0)])?;
            }
        }
        Ok(Undefined)
    }

    fn remove_glow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.truth(u.get(this, "_data")?))
            && (u.equals(u.path(this, &["_data", "isNew"])?, Flag(true))))
            && (!u.equals(u.path(this, &["glow", "currentFrame"])?, Number(1.0)))
        {
            u.set(u.get(this, "_data")?, "isNew", Flag(false))?;
            u.send(u.get(this, "glow")?, "gotoAndStop", &[Number(1.0)])?;
        }
        Ok(Undefined)
    }

    fn shop_locked(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.equals(u.get(item, "descriptor")?, Number(200.0)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(item, "canBuy")?)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(u.class("survarium.range.RangeSandbox")?, "tryingItems")?)))
            }
        })))
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let locked: Value;

        let v_item_data = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
        if u.truth(v_item_data) {
            locked = Flag(u.truth(u.send(
                u.class("survarium.item.InventoryItem")?,
                "shopLocked",
                &[v_item_data],
            )?));
            u.set(u.get(this, "lockedText")?, "visible", locked)?;
            if u.truth(locked) {
                u.set(
                    u.path(this, &["lockedText", "textFieldLock"])?,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
                )?;
                u.set(
                    u.path(this, &["lockedText", "textFieldLock"])?,
                    "text",
                    u.path(this, &["_data", "unlockLevelLabel"])?,
                )?;
                u.set(
                    u.path(this, &["lockedText", "textFieldLock"])?,
                    "width",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.plus(
                                u.path(this, &["lockedText", "textFieldLock", "textWidth"])?,
                                Number(5.0),
                            ),
                            Number(157.0),
                        ],
                    )?,
                )?;
                u.set(
                    u.get(this, "lockedText")?,
                    "x",
                    Number(((181.0) - (u.number(u.path(this, &["lockedText", "width"])?))) / (2.0)),
                )?;
            }
            u.set(this, "_content", u.get(v_item_data, "icon")?)?;
        } else {
            u.set(this, "_content", Null)?;
        }
        if u.truth(u.get(this, "contentCanvas")?) {
            u.set(u.get(this, "contentCanvas")?, "visible", Flag(false))?;
        }
        if u.truth(u.get(this, "itemRenderer")?) {
            u.set(u.get(this, "itemRenderer")?, "data", v_item_data)?;
            u.send(u.get(this, "itemRenderer")?, "invalidateData", &[])?;
            u.send(u.get(this, "itemRenderer")?, "validateNow", &[])?;
            u.set(
                u.get(this, "itemRenderer")?,
                "alpha",
                if u.truth(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "greyed",
                    &[v_item_data],
                )?) {
                    Number(0.35)
                } else {
                    Number(1.0)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn update_slot_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_item_data: Value;
        let locked: Value;

        if (u.truth(u.get(this, "itemRenderer")?)) && (u.truth(u.get(this, "_data")?)) {
            v_item_data = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
            locked = Flag(u.truth({
                let test = u.send(
                    u.class("survarium.item.InventoryItem")?,
                    "shopLocked",
                    &[v_item_data],
                )?;
                if u.truth(test) {
                    test
                } else {
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "greyed",
                        &[v_item_data],
                    )?
                }
            }));
            u.set(
                u.get(this, "itemRenderer")?,
                "alpha",
                if u.truth(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "greyed",
                    &[v_item_data],
                )?) {
                    Number(0.35)
                } else {
                    Number(1.0)
                },
            )?;
            if u.truth(locked) {
                u.send(u.get(this, "itemRenderer")?, "updateState", &[Number(2.0)])?;
            } else {
                u.send(
                    u.get(this, "itemRenderer")?,
                    "updateState",
                    &[
                        if (u.truth(u.get(this, "_selected")?))
                            || (u.equals(u.get(this, "_state")?, u.text("over")))
                        {
                            Number(0.0)
                        } else {
                            Number(1.0)
                        },
                    ],
                )?;
            }
            u.set(
                u.get(this, "itemRenderer")?,
                "y",
                if u.equals(u.get(this, "_state")?, u.text("down")) {
                    Number(1.0)
                } else {
                    Number(0.0)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn get_state_prefix(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_selected")?) {
            return Ok(u.text("selected_"));
        }
        Ok(u.text(""))
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut this_label: Value;
        u.set(this, "_state", state)?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
        let prefix = u.coerce(u.send(this, "getStatePrefix", &[])?, Kind::String);
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let sl = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut j = Number(0.0);
        while u.compare(j, sl, Comparison::Less) {
            u.iteration()?;
            this_label = u.coerce(u.plus(prefix, u.at(states, j)?), Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_label)?) {
                u.set(this, "_newFrame", this_label)?;
                u.send(this, "invalidateState", &[])?;
                return Ok(Undefined);
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_drag_enabling(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_item_data: Value;
        let locked: Value;

        if u.truth(u.get(this, "_data")?) {
            v_item_data = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
            if u.equals(u.get(v_item_data, "descriptor")?, Number(300.0)) {
                u.set(this, "dragEnabled", Flag(false))?;
                return Ok(Undefined);
            }
            locked = Flag(u.truth({
                let test = u.send(
                    u.class("survarium.item.InventoryItem")?,
                    "shopLocked",
                    &[v_item_data],
                )?;
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = Flag(!(u.truth(u.get(v_item_data, "isStack")?)));
                        if u.truth(test) {
                            test
                        } else {
                            {
                                let test = u.get(v_item_data, "isStack")?;
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(u.get(v_item_data, "value")?, Number(0.0)))
                                }
                            }
                        }
                    }
                }
            }));
            u.set(this, "dragEnabled", {
                let test = {
                    let test = Flag(!(u.truth(locked)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.get(v_item_data, "descriptor")?, Number(0.0)))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(
                        !(u.truth(u.send(
                            u.class("survarium.upgrade.UpgradeWindow")?,
                            "greyed",
                            &[v_item_data],
                        )?)),
                    )
                }
            })?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "handleDragEnabling", &[])?;
        }
        u.set(this, "visible", Flag(!u.get(this, "_data")?.missing()))?;
        u.base_send(this, "survarium.controls.ListDragSlot", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateGlow", &[])?;
        }
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod item_details_view {
    use super::*;
    pub const ITEM_DETAILS_VIEW: Panel = Panel {
        name: "survarium.item.ItemDetailsView",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("SUBROW_INDENT", Kind::Number),
            Field("SUBROW_STRIDE", Kind::Number),
            Method("read", read),
            Method("stepIn", step_in),
        ],
        instance: &[
            Field("contentHeight", Kind::Number),
            Read("height", get_height),
            Method("show", show),
            Method("linesOf", lines_of),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "contentHeight")?)))
    }

    fn read(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let effects = args.get(1).copied().unwrap_or(Null);

        let weapon = u.send(
            u.class("survarium.item.WeaponDetails")?,
            "read",
            &[item, effects],
        )?;
        Ok(if !weapon.missing() {
            weapon
        } else {
            u.send(u.class("survarium.item.AmmoDetails")?, "read", &[item])?
        })
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let details = Value::arg(args, 0);
        let expanded = Flag(u.truth(Value::arg(args, 1)));
        let original = Value::arg(args, 2);
        let effects = args.get(3).copied().unwrap_or(Null);

        let mut other: Value;

        let mut entry: Value;
        let mut caption: Value;
        let mut wrapper: Value;
        let mut row: Value;
        let mut compared: Value;
        let mut low: Value;
        let mut high: Value;
        let mut lines: Value;

        while u.truth(u.get(this, "numChildren")?) {
            u.iteration()?;
            u.send(
                this,
                "removeChildAt",
                &[Number((u.number(u.get(this, "numChildren")?)) - (1.0))],
            )?;
        }
        u.set(this, "contentHeight", Number(0.0))?;
        if details.missing() {
            return Ok(Undefined);
        }
        u.set(this, "x", u.get(original, "x")?)?;
        u.set(this, "scaleX", u.get(original, "scaleX")?)?;
        u.set(this, "scaleY", u.get(original, "scaleY")?)?;
        let stride = Number(
            (u.number(u.path(original, &["diff_2", "y"])?))
                - (u.number(u.path(original, &["diff_1", "y"])?)),
        );
        let mut next_y = Number(0.0);
        let mut secondary = u.send(
            u.class("survarium.item.ItemDetailsView")?,
            "read",
            &[u.send(original, "getSecondaryData", &[])?, effects],
        )?;
        if (!secondary.missing())
            && (!u.equals(
                u.get(secondary, "constructor")?,
                u.get(details, "constructor")?,
            ))
        {
            secondary = Null;
        }
        let entries = u.send(details, "rows", &[expanded, secondary])?;
        let peer = if secondary.missing() {
            u.list(&[])
        } else {
            u.send(secondary, "rows", &[expanded, details])?
        };
        let peer_stats = u.record(&[]);
        {
            let iteration_values = peer;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                other = u.at(iteration_values, key_of)?;
                if u.equals(u.get(other, "kind")?, u.text("stat")) {
                    u.put(peer_stats, u.get(other, "id")?, other)?;
                }
            }
        }
        let mut index = Number(0.0);
        while u.compare(index, u.get(entries, "length")?, Comparison::Less) {
            u.iteration()?;
            entry = u.at(entries, index)?;
            if !u.equals(u.get(entry, "kind")?, u.text("stat")) {
                caption = u.construct(u.class("survarium.item.WeaponDetailCaption")?, &[entry])?;
                u.send(this, "addChild", &[caption])?;
                if (u.equals(u.get(entry, "kind")?, u.text("heading")))
                    && (u.compare(index, Number(0.0), Comparison::Greater))
                {
                    next_y = Number(u.number(u.plus(next_y, Number(6.0))));
                }
                {
                    let target_obj = caption;
                    u.set(
                        target_obj,
                        "x",
                        u.plus(u.get(target_obj, "x")?, u.path(original, &["diff_1", "x"])?),
                    )?
                };
                {
                    let target_obj = caption;
                    u.set(
                        target_obj,
                        "y",
                        u.plus(
                            u.get(target_obj, "y")?,
                            u.plus(u.path(original, &["diff_1", "y"])?, next_y),
                        ),
                    )?
                };
                next_y = Number(u.number(u.plus(next_y, u.get(caption, "contentHeight")?)));
                index = Number(f64::from(u.int(Number((u.number(index)) + 1.0))));
                continue;
            }
            wrapper = u.construct(u.class("temp_test_fla.weapon_compare_mc_8")?, &[])?;
            u.send(this, "addChild", &[wrapper])?;
            u.set(wrapper, "x", u.path(original, &["diff_1", "x"])?)?;
            u.set(
                wrapper,
                "y",
                u.plus(u.path(original, &["diff_1", "y"])?, next_y),
            )?;
            u.set(u.get(wrapper, "background")?, "visible", Flag(false))?;
            row = u.get(wrapper, "indicator")?;
            compared = u.at(peer_stats, u.get(entry, "id")?)?;
            if u.equals(
                u.path(entry, &["comparison", "kind"])?,
                u.text("lower-range"),
            ) {
                u.set(row, "direction", Flag(false))?;
                u.set(row, "value", u.set(row, "compare", Number(0.0))?)?;
                if (!compared.missing())
                    && (u.equals(
                        u.path(compared, &["comparison", "kind"])?,
                        u.text("lower-range"),
                    ))
                {
                    low = Number(
                        (u.number(u.path(entry, &["comparison", "low"])?))
                            - (u.number(u.path(compared, &["comparison", "low"])?)),
                    );
                    high = Number(
                        (u.number(u.path(entry, &["comparison", "high"])?))
                            - (u.number(u.path(compared, &["comparison", "high"])?)),
                    );
                    if ((u.compare(low, Number(0.0), Comparison::LessEqual))
                        && (u.compare(high, Number(0.0), Comparison::LessEqual)))
                        && ((u.compare(low, Number(0.0), Comparison::Less))
                            || (u.compare(high, Number(0.0), Comparison::Less)))
                    {
                        u.set(row, "compare", Number(1.0))?;
                    } else if ((u.compare(low, Number(0.0), Comparison::GreaterEqual))
                        && (u.compare(high, Number(0.0), Comparison::GreaterEqual)))
                        && ((u.compare(low, Number(0.0), Comparison::Greater))
                            || (u.compare(high, Number(0.0), Comparison::Greater)))
                    {
                        u.set(row, "value", Number(1.0))?;
                    }
                }
            } else if !u.equals(u.path(entry, &["comparison", "kind"])?, u.text("neutral")) {
                u.set(
                    row,
                    "direction",
                    Flag(u.equals(u.path(entry, &["comparison", "kind"])?, u.text("higher"))),
                )?;
                u.set(row, "value", u.path(entry, &["comparison", "value"])?)?;
                if u.path(entry, &["comparison", "against"])? != Undefined {
                    u.set(row, "compare", u.path(entry, &["comparison", "against"])?)?;
                } else {
                    u.set(
                        row,
                        "compare",
                        if (compared.missing())
                            || (!u.equals(
                                u.path(compared, &["comparison", "kind"])?,
                                u.path(entry, &["comparison", "kind"])?,
                            ))
                        {
                            u.path(entry, &["comparison", "value"])?
                        } else {
                            u.path(compared, &["comparison", "value"])?
                        },
                    )?;
                }
            } else {
                u.set(row, "value", u.set(row, "compare", Number(0.0))?)?;
            }
            u.send(
                row,
                "setDetailText",
                &[
                    u.get(entry, "label")?,
                    u.get(entry, "value")?,
                    u.get(entry, "verdict")?,
                ],
            )?;
            u.send(row, "validateNow", &[])?;
            if u.truth(u.get(entry, "child")?) {
                u.send(u.class("survarium.item.ItemDetailsView")?, "stepIn", &[row])?;
            }
            lines = Number(f64::from(u.int(u.get(row, "detailLines")?)));
            if (!compared.missing())
                && ((!u.equals(u.get(compared, "label")?, u.get(entry, "label")?))
                    || ((!effects.missing())
                        && (!u.equals(u.get(compared, "value")?, u.get(entry, "value")?))))
            {
                lines = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "max",
                    &[lines, u.send(this, "linesOf", &[compared])?],
                )?)));
            }
            next_y = Number(u.number(u.plus(
                next_y,
                Number(
                    ((u.number(stride))
                        * (u.number(u.send(u.class("Math")?, "max", &[Number(1.0), lines])?)))
                        * (u.number(if u.truth(u.get(entry, "child")?) {
                            u.get(u.class("survarium.item.ItemDetailsView")?, "SUBROW_STRIDE")?
                        } else {
                            Number(1.0)
                        })),
                ),
            )));
            index = Number(f64::from(u.int(Number((u.number(index)) + 1.0))));
        }
        u.set(
            this,
            "contentHeight",
            Number((u.number(next_y)) * (u.number(u.get(this, "scaleY")?))),
        )?;
        Ok(Undefined)
    }

    fn lines_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let entry = Value::arg(args, 0);

        let probe = u.construct(u.class("temp_test_fla.weapon_compare_mc_8")?, &[])?;
        u.send(this, "addChild", &[probe])?;
        u.send(
            u.get(probe, "indicator")?,
            "setDetailText",
            &[u.get(entry, "label")?, u.get(entry, "value")?],
        )?;
        u.send(u.get(probe, "indicator")?, "validateNow", &[])?;
        let lines = Number(f64::from(
            u.int(u.path(probe, &["indicator", "detailLines"])?),
        ));
        u.send(this, "removeChild", &[probe])?;
        Ok(Number(f64::from(u.int(lines))))
    }

    fn step_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        {
            let target_obj = u.get(row, "textFieldLabel")?;
            u.set(
                target_obj,
                "x",
                u.plus(u.get(target_obj, "x")?, u.get(this, "SUBROW_INDENT")?),
            )?
        };
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SUBROW_INDENT", Number(16.0))?;
        u.set(this, "SUBROW_STRIDE", Number(0.8))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "contentHeight", Number(0.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod item_factory {
    use super::*;
    pub const ITEM_FACTORY: Panel = Panel {
        name: "survarium.item.ItemFactory",
        base: "Object",
        interfaces: &["survarium.interfaces.IItemFactory"],
        shared: &[
            Field("_itemsAgreements", Kind::Reference),
            Method("setItemsCompatibility", set_items_compatibility),
            Method("getItemCombableItemNames", get_item_combable_item_names),
            Method("getList", get_list),
            Method("getPair", get_pair),
            Method("isSame", is_same),
            Method("getCategory", get_category),
            Method("filterGroup", filter_group),
            Field("_copies", Kind::Reference),
            Method("copies", copies),
            Method("isOtherForm", is_other_form),
            Method("hasOtherForm", has_other_form),
            Method("formName", form_name),
            Method("plainOf", plain_of),
            Method("isCraftDonor", is_craft_donor),
            Method("isItemCraftable", is_item_craftable),
            Method("camouflageIcons", camouflage_icons),
            Method("inventoryIcon", inventory_icon),
        ],
        instance: &[
            Field("_propsDescriptor", Kind::Reference),
            Field("_itemDescriptor", Kind::Reference),
            Field("_rewardIcons", Kind::Reference),
            Method("registerItemDescriptor", register_item_descriptor),
            Method("getInventoryItem", get_inventory_item),
            Method("createBaseItem", create_base_item),
            Method("createItem", create_item),
            Method("createItemData", create_item_data),
            Method("fillModifierDescription", fill_modifier_description),
            Method("fillModifiersDescription", fill_modifiers_description),
            Method("getItemData", get_item_data),
            Method("setRewardIcons", set_reward_icons),
            Method("fillRewardItems", fill_reward_items),
            Method("updateItemTipText", update_item_tip_text),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn set_items_compatibility(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pairs = Value::arg(args, 0);
        let mut pair: Value;

        let mut i = Number(0.0);

        while u.compare(i, u.get(pairs, "length")?, Comparison::Less) {
            u.iteration()?;
            pair = u.at(pairs, i)?;
            if !(u.truth(u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "addCompatibility",
                &[
                    Number(f64::from(u.int(u.get(pair, "first_item_dict_id")?))),
                    Number(f64::from(u.int(u.get(pair, "second_item_dict_id")?))),
                ],
            )?)) {
                if !(u.truth(u.at(
                    u.get(this, "_itemsAgreements")?,
                    u.get(pair, "first_item_dict_id")?,
                )?)) {
                    u.put(
                        u.get(this, "_itemsAgreements")?,
                        u.get(pair, "first_item_dict_id")?,
                        u.construct(u.class("Array")?, &[])?,
                    )?;
                }
                u.send(
                    u.at(
                        u.get(this, "_itemsAgreements")?,
                        u.get(pair, "first_item_dict_id")?,
                    )?,
                    "push",
                    &[u.get(pair, "second_item_dict_id")?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn get_item_combable_item_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let result = u.send(this, "getList", &[value])?;
        Ok(result)
    }

    fn get_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut partners: Value;
        let count: Value;
        let mut key: Value;
        let mut i: Value;
        let item_ids = u.construct(u.class("Array")?, &[])?;

        if !u.at(u.get(this, "_itemsAgreements")?, dict_id)?.missing() {
            partners = u.at(u.get(this, "_itemsAgreements")?, dict_id)?;
            count = Number(f64::from(u.int(u.get(partners, "length")?) as u32));
            i = Number(0.0);

            while u.compare(i, count, Comparison::Less) {
                u.iteration()?;
                u.send(item_ids, "push", &[u.at(partners, i)?])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        {
            let iteration_values = u.get(this, "_itemsAgreements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if !u.equals(key, u.send(dict_id, "toString", &[])?) {
                    partners = u.at(u.get(this, "_itemsAgreements")?, key)?;
                    if !u.equals(u.send(partners, "indexOf", &[dict_id])?, Number(-1.0)) {
                        u.send(item_ids, "push", &[Number(f64::from(u.int(key)))])?;
                    }
                }
            }
        }
        u.send(item_ids, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        Ok(item_ids)
    }

    fn get_pair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let first_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let second_id = Number(f64::from(u.int(Value::arg(args, 1))));
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, first_id)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, first_id)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[second_id],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, second_id)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, second_id)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[first_id],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        Ok(Flag(false))
    }

    fn is_same(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let first_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let second_id = Number(f64::from(u.int(Value::arg(args, 1))));

        let first_list = u.send(this, "getList", &[first_id])?;
        let second_list = u.send(this, "getList", &[second_id])?;
        if !u.equals(u.get(first_list, "length")?, u.get(second_list, "length")?) {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);

        while u.compare(i, u.get(first_list, "length")?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(u.at(first_list, i)?, u.at(second_list, i)?) {
                return Ok(Flag(false));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(true))
    }

    fn get_category(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v_cat = Number(f64::from(u.int(Value::arg(args, 0))));

        let current_item_category_id = Number(f64::from(u.int(v_cat)));
        if ((((((u.equals(current_item_category_id, Number(1.0)))
            || (u.equals(current_item_category_id, Number(2.0))))
            || (u.equals(current_item_category_id, Number(3.0))))
            || (u.equals(current_item_category_id, Number(4.0))))
            || (u.equals(current_item_category_id, Number(5.0))))
            || (u.equals(current_item_category_id, Number(6.0))))
            || (u.equals(current_item_category_id, Number(7.0)))
        {
            return Ok(Number(f64::from(u.int(Number(1.0)))));
        }
        if (((((u.equals(current_item_category_id, Number(8.0)))
            || (u.equals(current_item_category_id, Number(13.0))))
            || (u.equals(current_item_category_id, Number(14.0))))
            || (u.equals(current_item_category_id, Number(15.0))))
            || (u.equals(current_item_category_id, Number(16.0))))
            || (u.equals(current_item_category_id, Number(17.0)))
        {
            return Ok(Number(f64::from(u.int(Number(2.0)))));
        }
        if ((((u.equals(current_item_category_id, Number(9.0)))
            || (u.equals(current_item_category_id, Number(18.0))))
            || (u.equals(current_item_category_id, Number(19.0))))
            || (u.equals(current_item_category_id, Number(20.0))))
            || (u.equals(current_item_category_id, Number(21.0)))
        {
            return Ok(Number(f64::from(u.int(Number(5.0)))));
        }
        if ((((u.equals(current_item_category_id, Number(25.0)))
            || (u.equals(current_item_category_id, Number(26.0))))
            || (u.equals(current_item_category_id, Number(27.0))))
            || (u.equals(current_item_category_id, Number(28.0))))
            || (u.equals(current_item_category_id, Number(29.0)))
        {
            return Ok(Number(f64::from(u.int(Number(4.0)))));
        }
        Ok(Number(f64::from(u.int(Number(3.0)))))
    }

    fn filter_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if u.equals(category, Number(22.0)) {
                Number(4.0)
            } else {
                u.send(this, "getCategory", &[category])?
            },
        ))))
    }

    fn copies(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = u.coerce(Value::arg(args, 0), Kind::String);
        let mut row: Value;

        if !(u.truth(u.get(this, "_copies")?)) {
            u.set(
                this,
                "_copies",
                u.record(&[
                    ("form", u.construct(u.class("Dictionary")?, &[])?),
                    ("base", u.construct(u.class("Dictionary")?, &[])?),
                ]),
            )?;
            {
                let iteration_values = u.get(u.class("survarium.data.ItemCopies")?, "form")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.put(
                        u.path(this, &["_copies", "form"])?,
                        u.get(row, "dict")?,
                        row,
                    )?;
                    u.put(u.path(this, &["_copies", "base"])?, u.get(row, "of")?, row)?;
                }
            }
        }
        u.at(u.get(this, "_copies")?, list)
    }

    fn is_other_form(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(
            !u.at(u.send(this, "copies", &[u.text("form")])?, dict_id)?
                .missing(),
        ))
    }

    fn has_other_form(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(
            !u.at(u.send(this, "copies", &[u.text("base")])?, dict_id)?
                .missing(),
        ))
    }

    fn form_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = {
            let test = u.at(u.send(this, "copies", &[u.text("form")])?, dict_id)?;
            if u.truth(test) {
                test
            } else {
                u.at(u.send(this, "copies", &[u.text("base")])?, dict_id)?
            }
        };
        Ok(u.coerce(
            if row.missing() {
                Null
            } else {
                u.string(u.get(row, "name")?)
            },
            Kind::String,
        ))
    }

    fn plain_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.at(u.send(this, "copies", &[u.text("form")])?, dict_id)?;
        Ok(Number(f64::from(u.int(if row.missing() {
            dict_id
        } else {
            Number(f64::from(u.int(u.get(row, "of")?)))
        }))))
    }

    fn is_craft_donor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let donor_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let item_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Flag(u.equals(
            u.send(this, "plainOf", &[donor_dict_id])?,
            u.send(this, "plainOf", &[item_dict_id])?,
        )))
    }

    fn is_item_craftable(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!(u.truth(u.get(value, "isStack")?)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(value, "descriptor")?,
                            Number(100.0),
                            Comparison::LessEqual,
                        ))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(u.get(value, "rank")?, Number(3.0), Comparison::Less))
                }
            };
            if !u.truth(test) {
                test
            } else {
                {
                    let test = {
                        let test = Flag(u.equals(u.get(value, "superCategory")?, Number(1.0)));
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.get(value, "superCategory")?, Number(2.0)))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(value, "superCategory")?, Number(5.0)))
                    }
                }
            }
        })))
    }

    fn camouflage_icons(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[
                if u.truth(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "isOwnCamouflage",
                    &[dict_id],
                )?) {
                    u.text("camo_paint")
                } else {
                    u.text("camo")
                },
            ],
        )
    }

    fn register_item_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let link = Value::arg(args, 0);
        u.set(this, "_itemDescriptor", link)?;
        Ok(Undefined)
    }

    fn get_inventory_item(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.construct(u.class("survarium.data.ItemData")?, &[])
    }

    fn inventory_icon(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let items = u.send(
            u.class("survarium.data.ItemDescriptor")?,
            "getItemDescriptor",
            &[u.text("InventoryItems")],
        )?;
        if ((u.compare(dict_id, Number(0.0), Comparison::LessEqual)) || (items.missing()))
            || (u.compare(
                u.send(items, "categoryOf", &[dict_id])?,
                Number(0.0),
                Comparison::Less,
            ))
        {
            return Ok(Null);
        }
        let description = u.send(items, "getItemDescription", &[dict_id])?;
        let row = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(description, "icon_row")?)))),
        ));
        let column = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(description, "icon_column")?)))),
        ));
        let kind = Number(f64::from(u.int(u.send(
            u.class("survarium.item.ItemFactory")?,
            "getCategory",
            &[Number(f64::from(u.int(u.get(description, "category")?)))],
        )?)));
        let sheet = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[if u.equals(kind, Number(2.0)) {
                u.text("weapons")
            } else {
                if u.equals(kind, Number(1.0)) {
                    u.text("equipment")
                } else {
                    u.text("consumables")
                }
            }],
        )?;
        if ((sheet.missing()) || (u.compare(row, Number(1.0), Comparison::Less)))
            || (u.compare(column, Number(1.0), Comparison::Less))
        {
            return Ok(Null);
        }
        u.send(
            sheet,
            "iconData",
            &[Number(
                (u.number(u.plus(
                    Number(((u.number(column)) - (1.0)) * (u.number(u.get(sheet, "rows")?))),
                    row,
                ))) - (1.0),
            )],
        )
    }

    fn create_base_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let icons: Value;

        let icon: Value;

        let ammo_ids: Value;

        let ammo_count: Value;
        let mut ammo_index: Value;
        let mut ammo_name: Value;
        let description = u.send(
            u.get(this, "_itemDescriptor")?,
            "getItemDescription",
            &[dict_id],
        )?;
        let item = u.construct(u.class("survarium.data.ItemData")?, &[])?;
        let super_category = Number(f64::from(u.int(u.send(
            u.class("survarium.item.ItemFactory")?,
            "getCategory",
            &[u.get(description, "category")?],
        )?)));
        if u.equals(super_category, Number(1.0)) {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("equipment")],
            )?;
        } else if u.equals(super_category, Number(2.0)) {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("weapons")],
            )?;
        } else if u.equals(super_category, Number(4.0)) {
            if ((u.equals(u.get(description, "category")?, Number(27.0)))
                || (u.equals(u.get(description, "category")?, Number(28.0))))
                || (u.equals(u.get(description, "category")?, Number(29.0)))
            {
                icons = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("vouchers")],
                )?;
            } else if u.equals(u.get(description, "category")?, Number(26.0)) {
                icons = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("decals")],
                )?;
            } else {
                icons = u.send(
                    u.class("survarium.item.ItemFactory")?,
                    "camouflageIcons",
                    &[dict_id],
                )?;
            }
        } else {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("consumables")],
            )?;
        }
        if (u.get(description, "icon_row")?.missing()) && (u.truth(icons)) {
            u.set(
                description,
                "icon_row",
                u.plus(
                    Number(
                        (u.number(u.get(description, "icon")?)) % (u.number(u.get(icons, "rows")?)),
                    ),
                    Number(1.0),
                ),
            )?;
            u.set(
                description,
                "icon_column",
                u.plus(
                    Number(f64::from(u.int(Number(
                        (u.number(u.get(description, "icon")?)) / (u.number(u.get(icons, "rows")?)),
                    )))),
                    Number(1.0),
                ),
            )?;
        }
        let icon_row = Number(f64::from(
            u.int(Number((u.number(u.get(description, "icon_row")?)) - (1.0))),
        ));
        let icon_column = Number(f64::from(u.int(Number(
            (u.number(u.get(description, "icon_column")?)) - (1.0),
        ))));
        if u.truth(icons) {
            u.set(
                item,
                "iconId",
                u.plus(
                    Number((u.number(icon_column)) * (u.number(u.get(icons, "rows")?))),
                    icon_row,
                ),
            )?;
            icon = u.send(icons, "getIcon", &[u.get(item, "iconId")?])?;
            u.set(item, "icon", icon)?;
            u.set(item, "dragIcon", u.send(icon, "clone", &[])?)?;
            u.set(item, "messIcon", u.send(icon, "clone", &[])?)?;
        } else {
            u.set(item, "iconId", Number(0.0))?;
            icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
            u.set(item, "icon", icon)?;
            u.set(item, "dragIcon", icon)?;
            u.set(item, "messIcon", icon)?;
        }
        if u.get(description, "double_handed")?.missing() {
            u.set(description, "double_handed", Flag(true))?;
        }
        u.set(
            item,
            "matchMakingLevel",
            u.get(description, "match_making_level")?,
        )?;
        u.set(
            item,
            "additionalSlots",
            u.get(description, "additional_slots")?,
        )?;
        u.set(item, "type", u.get(description, "voucher_type")?)?;
        u.set(item, "superCategory", super_category)?;
        u.set(item, "category", u.get(description, "category")?)?;
        u.set(
            item,
            "isWeapon",
            Flag(u.equals(super_category, Number(2.0))),
        )?;
        u.set(item, "isStack", u.get(description, "is_stack")?)?;
        u.set(
            item,
            "oneHanded",
            Flag(!(u.truth(u.get(description, "double_handed")?))),
        )?;
        u.set(item, "name", u.get(description, "name")?)?;
        u.set(item, "dictId", dict_id)?;
        if u.get(description, "modifiers")?.missing() {
            u.set(description, "modifiers", u.list(&[]))?;
        }
        u.set(item, "modifiers", u.get(description, "modifiers")?)?;
        u.set(item, "modifiersDefault", u.get(description, "modifiers")?)?;
        u.set(item, "rank", u.get(description, "rarity_level")?)?;
        u.set(
            item,
            "fromBundle",
            Flag(u.compare(u.get(item, "rank")?, Number(0.0), Comparison::Greater)),
        )?;
        let default_count = Number(f64::from(
            u.int(u.path(item, &["modifiersDefault", "length"])?) as u32,
        ));
        let mut i = Number(0.0);

        while u.compare(i, default_count, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(item, "modifiersDefault")?, i)?,
                "isDefault",
                Flag(true),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(item, "properties", u.get(description, "item_properties")?)?;
        u.send(u.class("survarium.item.WeaponMovement")?, "expose", &[item])?;
        if u.truth(u.get(description, "descr")?) {
            u.set(item, "itemDescription", u.get(description, "descr")?)?;
        }
        u.set(item, "cost", u.get(description, "cost")?)?;
        u.set(item, "itemLevel", u.get(description, "level")?)?;
        if u.get(description, "camo_available")?.missing() {
            u.set(description, "camo_available", Number(1.0))?;
        }
        if u.get(description, "decal_available")?.missing() {
            u.set(description, "decal_available", Number(0.0))?;
        }
        u.set(item, "sellers", u.get(description, "sellers")?)?;
        u.set(item, "camoAvailable", u.get(description, "camo_available")?)?;
        u.set(
            item,
            "decalAvailable",
            u.get(description, "decal_available")?,
        )?;
        if u.get(description, "upgrades_available")?.missing() {
            u.set(description, "upgrades_available", Number(4.0))?;
        }
        u.set(
            item,
            "upgradesAvailable",
            u.get(description, "upgrades_available")?,
        )?;
        u.set(item, "weight", u.get(description, "weight")?)?;
        u.set(item, "clipSize", u.get(description, "clip_size")?)?;
        u.set(
            item,
            "quickSlotItemSize",
            u.send(
                u.class("survarium.constants.QuickSlotSize")?,
                "of",
                &[description],
            )?,
        )?;
        u.set(item, "clipsInBag", u.get(description, "clips_in_bag")?)?;
        if !u.get(description, "required_bags")?.missing() {
            u.set(
                item,
                "clipsInBag",
                Number((1.0) / (u.number(u.get(description, "required_bags")?))),
            )?;
        }
        let mut ammo_list = u.text("");
        if u.truth(u.get(item, "isWeapon")?) {
            if !(u.truth(u.get(description, "ammo_text")?)) {
                ammo_ids = Null;
                if u.truth(ammo_ids) {
                    _ = u.text("");
                    ammo_count = Number(f64::from(u.int(u.get(ammo_ids, "length")?) as u32));
                    u.set(item, "ammoText", u.text(""))?;
                    ammo_index = Number(0.0);

                    while u.compare(ammo_index, ammo_count, Comparison::Less) {
                        u.iteration()?;
                        ammo_name = u.coerce(
                            u.get(
                                u.send(
                                    u.get(this, "_itemDescriptor")?,
                                    "getItemDescription",
                                    &[u.at(ammo_ids, ammo_index)?],
                                )?,
                                "name",
                            )?,
                            Kind::String,
                        );
                        if u.truth(ammo_name) {
                            ammo_list = u.coerce(
                                u.plus(
                                    ammo_list,
                                    u.add(&[u.text("   "), ammo_name, u.text("\x0a")]),
                                ),
                                Kind::String,
                            );
                            {
                                let target_obj = item;
                                u.set(
                                    target_obj,
                                    "ammoText",
                                    u.plus(
                                        u.get(target_obj, "ammoText")?,
                                        u.plus(
                                            if u.equals(ammo_index, Number(0.0)) {
                                                u.text("")
                                            } else {
                                                u.text(", ")
                                            },
                                            ammo_name,
                                        ),
                                    ),
                                )?
                            };
                        }
                        ammo_index =
                            Number(f64::from(u.int(Number((u.number(ammo_index)) + 1.0)) as u32));
                    }
                }
                u.set(description, "ammo_text", u.get(item, "ammoText")?)?;
            } else {
                u.set(item, "ammoText", u.get(description, "ammo_text")?)?;
            }
        }
        Ok(item)
    }

    fn create_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let default_faction_id = args.get(1).copied().unwrap_or(Number(-1.0));

        let faction_icons = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("factionItemIcons")],
        )?;
        let description = u.send(
            u.get(this, "_itemDescriptor")?,
            "getItemDescription",
            &[dict_id],
        )?;
        let item = u.send(this, "createBaseItem", &[dict_id])?;
        let mut faction_id = Number(f64::from(u.int(default_faction_id)));
        if (u.truth(description)) && (u.truth(u.get(description, "sellers")?)) {
            if u.equals(
                u.get(
                    u.cast(u.get(description, "sellers")?, u.class("Array")?),
                    "length",
                )?,
                Number(1.0),
            ) {
                faction_id = Number(f64::from(u.int(u.get(
                    u.at(u.get(description, "sellers")?, Number(0.0))?,
                    "faction_id",
                )?)));
            } else {
                faction_id = Number(f64::from(u.int(Number(-1.0))));
            }
        }
        let seller_icon: Value =
            if (!u.equals(faction_id, Number(-1.0))) && (u.truth(faction_icons)) {
                u.send(faction_icons, "getIcon", &[faction_id])?
            } else {
                Null
            };
        u.set(item, "sellerIcon", seller_icon)?;
        u.set(item, "factionId", faction_id)?;
        Ok(item)
    }

    fn create_item_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_info = Value::arg(args, 0);

        if u.get(item_info, "dictId")?.missing() {
            u.set(item_info, "dictId", Number(70.0))?;
        }
        let item = u.send(
            this,
            "createItem",
            &[u.get(item_info, "dictId")?, u.get(item_info, "faction_id")?],
        )?;
        u.set(item, "value", u.get(item_info, "condition_or_stack")?)?;
        if !u.get(item_info, "double_handed")?.missing() {
            u.set(
                item,
                "oneHanded",
                Flag(!(u.truth(u.get(item_info, "double_handed")?))),
            )?;
        }
        u.send(
            u.class("survarium.item.WeaponParts")?,
            "update",
            &[item, item_info],
        )?;
        if u.truth(u.get(item_info, "cost")?) {
            u.set(item, "cost", u.get(item_info, "cost")?)?;
        }
        u.set(item, "camoItem", u.get(item_info, "camo_item")?)?;
        u.set(item, "decalItem", u.get(item_info, "decal_item")?)?;
        u.send(this, "updateItemTipText", &[item])?;
        Ok(item)
    }

    fn fill_modifier_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let modifier = Value::arg(args, 0);
        let mut prop_desc: Value;

        let mut prop: Value;
        let mut prop_value: Value;
        let mut postfix: Value;
        let mut sign: Value;
        let mut color: Value;
        let mut line: Value;
        u.set(
            this,
            "_propsDescriptor",
            u.send(
                u.class("survarium.data.PropertiesDescriptor")?,
                "getPropertiesDescriptor",
                &[u.text("properties")],
            )?,
        )?;
        let props = u.get(modifier, "props")?;
        u.set(modifier, "textValue", u.text(""))?;
        {
            let iteration_values = props;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                prop_value = Number(u.number(u.get(prop, "prop_value")?));
                if !u.equals(prop_value, Number(u.number(u.get(prop, "prop_value")?))) {
                    _ = Number(u.number(u.send(
                        u.class("survarium.Util")?,
                        "stringToNumber",
                        &[u.get(prop, "prop_value")?],
                    )?));
                }
                prop_desc = u.send(
                    u.get(this, "_propsDescriptor")?,
                    "getPropertyDescription",
                    &[u.get(prop, "prop_id")?],
                )?;
                if u.truth(prop_desc) {
                    postfix = u.coerce(
                        if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                            u.get(prop_desc, "postfix")?
                        } else {
                            u.text("%")
                        },
                        Kind::String,
                    );
                    sign = u.coerce(
                        if u.compare(
                            u.get(prop, "prop_value")?,
                            Number(0.0),
                            Comparison::GreaterEqual,
                        ) {
                            u.text("+")
                        } else {
                            u.text("")
                        },
                        Kind::String,
                    );
                    color = u.coerce(
                        u.send(
                            u.class("survarium.item.ModificationRolls")?,
                            "style",
                            &[
                                prop_desc,
                                u.get(prop, "prop_id")?,
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?,
                            ],
                        )?,
                        Kind::String,
                    );
                    prop_value = Number(u.number(
                        if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                            u.get(prop, "prop_value")?
                        } else {
                            u.send(
                                u.class("survarium.Util")?,
                                "percent",
                                &[u.get(prop, "prop_value")?],
                            )?
                        },
                    ));
                    line = u.coerce(
                        u.add(&[
                            u.get(prop_desc, "prop_name")?,
                            u.text(": "),
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[
                                    u.add(&[
                                        sign,
                                        u.send(
                                            u.class("survarium.Util")?,
                                            "fixed",
                                            &[prop_value, Number(2.0)],
                                        )?,
                                        if u.truth(postfix) {
                                            postfix
                                        } else {
                                            u.text("")
                                        },
                                    ]),
                                    color,
                                ],
                            )?,
                        ]),
                        Kind::String,
                    );
                    {
                        let target_obj = modifier;
                        u.set(
                            target_obj,
                            "textValue",
                            u.plus(
                                u.get(target_obj, "textValue")?,
                                u.plus(line, u.text("\x0a")),
                            ),
                        )?
                    };
                }
            }
        }
        Ok(Undefined)
    }

    fn fill_modifiers_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut prop_desc: Value;
        let mut postfix: Value;
        let mut sign: Value;
        let mut color: Value;

        let mut props: Value;
        let mut prop: Value;
        let mut prop_value: Value;
        let mut line: Value;
        let mut total_line: Value;
        u.set(
            this,
            "_propsDescriptor",
            u.send(
                u.class("survarium.data.PropertiesDescriptor")?,
                "getPropertiesDescriptor",
                &[u.text("properties")],
            )?,
        )?;
        let modifiers = u.get(item, "modifiers")?;
        if !(u.truth(modifiers)) {
            return Ok(Undefined);
        }
        let mut summary = u.text("");
        let totals = u.construct(u.class("Object")?, &[])?;
        _ = u.coerce(u.get(item, "name")?, Kind::String);
        let mut i = Number(0.0);

        while u.compare(i, u.get(modifiers, "length")?, Comparison::Less) {
            u.iteration()?;
            props = u.get(u.at(modifiers, i)?, "props")?;
            u.set(u.at(modifiers, i)?, "textValue", u.text(""))?;
            {
                let iteration_values = props;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    prop = u.at(iteration_values, key_of)?;
                    if u.at(totals, u.get(prop, "prop_id")?)?.missing() {
                        u.put(
                            totals,
                            u.get(prop, "prop_id")?,
                            u.record(&[
                                ("prop_id", u.get(prop, "prop_id")?),
                                ("prop_value", Number(0.0)),
                                ("modifier", u.at(modifiers, i)?),
                            ]),
                        )?;
                    }
                    prop_value = Number(u.number(u.get(prop, "prop_value")?));
                    if !u.equals(prop_value, Number(u.number(u.get(prop, "prop_value")?))) {
                        prop_value = Number(u.number(u.send(
                            u.class("survarium.Util")?,
                            "stringToNumber",
                            &[u.get(prop, "prop_value")?],
                        )?));
                    }
                    {
                        let target_obj = u.at(totals, u.get(prop, "prop_id")?)?;
                        u.set(
                            target_obj,
                            "prop_value",
                            u.plus(u.get(target_obj, "prop_value")?, prop_value),
                        )?
                    };
                    prop_desc = u.send(
                        u.get(this, "_propsDescriptor")?,
                        "getPropertyDescription",
                        &[u.get(prop, "prop_id")?],
                    )?;
                    if u.truth(prop_desc) {
                        postfix = u.coerce(
                            if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                                u.get(prop_desc, "postfix")?
                            } else {
                                u.text("%")
                            },
                            Kind::String,
                        );
                        sign = u.coerce(
                            if u.compare(
                                u.get(prop, "prop_value")?,
                                Number(0.0),
                                Comparison::GreaterEqual,
                            ) {
                                u.text("+")
                            } else {
                                u.text("")
                            },
                            Kind::String,
                        );
                        color = u.coerce(
                            u.send(
                                u.class("survarium.item.ModificationRolls")?,
                                "style",
                                &[
                                    prop_desc,
                                    u.get(prop, "prop_id")?,
                                    u.send(
                                        u.class("survarium.item.ModificationRolls")?,
                                        "value",
                                        &[prop],
                                    )?,
                                ],
                            )?,
                            Kind::String,
                        );
                        prop_value = Number(u.number(
                            if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                                u.get(prop, "prop_value")?
                            } else {
                                u.send(
                                    u.class("survarium.Util")?,
                                    "percent",
                                    &[u.get(prop, "prop_value")?],
                                )?
                            },
                        ));
                        line = u.coerce(
                            u.add(&[
                                u.get(prop_desc, "prop_name")?,
                                u.text(": "),
                                u.send(
                                    u.class("survarium.Util")?,
                                    "styledChar",
                                    &[
                                        u.add(&[
                                            sign,
                                            u.send(
                                                u.class("survarium.Util")?,
                                                "fixed",
                                                &[prop_value, Number(2.0)],
                                            )?,
                                            if u.truth(postfix) {
                                                postfix
                                            } else {
                                                u.text("")
                                            },
                                        ]),
                                        color,
                                    ],
                                )?,
                            ]),
                            Kind::String,
                        );
                        {
                            let target_obj = u.at(modifiers, i)?;
                            u.set(
                                target_obj,
                                "textValue",
                                u.plus(
                                    u.get(target_obj, "textValue")?,
                                    u.plus(line, u.text("\x0a")),
                                ),
                            )?
                        };
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        {
            let iteration_values = totals;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                prop_desc = u.send(
                    u.get(this, "_propsDescriptor")?,
                    "getPropertyDescription",
                    &[u.get(prop, "prop_id")?],
                )?;
                if u.truth(prop_desc) {
                    if u.get(prop_desc, "postfix")?.missing() {
                        u.set(prop_desc, "postfix", u.text(""))?;
                    }
                    postfix = u.coerce(
                        if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                            u.get(prop_desc, "postfix")?
                        } else {
                            u.text("%")
                        },
                        Kind::String,
                    );
                    sign = u.coerce(
                        if u.compare(
                            u.get(prop, "prop_value")?,
                            Number(0.0),
                            Comparison::GreaterEqual,
                        ) {
                            u.text("+")
                        } else {
                            u.text("")
                        },
                        Kind::String,
                    );
                    if u.get(prop_desc, "modifier_type")?.missing() {
                        u.set(prop_desc, "modifier_type", Number(2.0))?;
                        u.set(prop_desc, "modifier_type", u.get(prop, "modifier_type")?)?;
                    }
                    prop_value = Number(u.number(
                        if u.equals(u.get(prop_desc, "modifier_type")?, Number(0.0)) {
                            u.get(prop, "prop_value")?
                        } else {
                            u.send(
                                u.class("survarium.Util")?,
                                "percent",
                                &[u.get(prop, "prop_value")?],
                            )?
                        },
                    ));
                    color = u.coerce(
                        u.send(
                            u.class("survarium.item.ModificationRolls")?,
                            "style",
                            &[
                                prop_desc,
                                u.get(prop, "prop_id")?,
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?,
                            ],
                        )?,
                        Kind::String,
                    );
                    total_line = u.coerce(
                        u.add(&[
                            u.get(prop_desc, "prop_name")?,
                            u.text(": "),
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[
                                    u.add(&[
                                        sign,
                                        u.send(
                                            u.class("survarium.Util")?,
                                            "fixed",
                                            &[prop_value, Number(2.0)],
                                        )?,
                                        postfix,
                                    ]),
                                    color,
                                ],
                            )?,
                        ]),
                        Kind::String,
                    );
                    if !(u.truth(u.path(prop, &["modifier", "textValue"])?)) {
                        u.set(u.get(prop, "modifier")?, "textValue", total_line)?;
                    }
                    summary = u.coerce(
                        u.plus(summary, u.plus(total_line, u.text("\x0a"))),
                        Kind::String,
                    );
                }
            }
        }
        u.set(item, "modifiersDescription", summary)?;
        Ok(Undefined)
    }

    fn get_item_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let result = u.send(
            u.get(this, "_itemDescriptor")?,
            "getItemDescription",
            &[dict_id],
        )?;
        Ok(result)
    }

    fn set_reward_icons(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_rewardIcons", value)?;
        Ok(Undefined)
    }

    fn fill_reward_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rewards = Value::arg(args, 0);

        let mut reward: Value;
        let mut item: Value;
        let count = Number(f64::from(u.int(u.get(rewards, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            reward = u.at(rewards, i)?;
            if u.equals(u.get(reward, "type")?, Number(3.0)) {
                item = u.send(this, "createBaseItem", &[u.get(reward, "param")?])?;
                if u.truth(u.get(item, "isStack")?) {
                    u.set(item, "value", u.get(reward, "amount")?)?;
                }
                u.set(item, "tipText", u.get(item, "name")?)?;
                u.set(reward, "data", item)?;
            } else if u.equals(u.get(reward, "type")?, Number(0.0)) {
                item = u.construct(u.class("survarium.data.ItemData")?, &[])?;
                u.set(
                    item,
                    "icon",
                    if u.truth(u.at(u.get(this, "_rewardIcons")?, u.get(reward, "type")?)?) {
                        u.send(
                            u.cast(
                                u.at(u.get(this, "_rewardIcons")?, u.get(reward, "type")?)?,
                                u.class("survarium.core.Icon")?,
                            ),
                            "clone",
                            &[],
                        )?
                    } else {
                        Null
                    },
                )?;
                u.set(item, "value", u.get(reward, "amount")?)?;
                u.set(item, "name", u.text(""))?;
                u.set(item, "isStack", Flag(true))?;
                u.set(item, "superCategory", Number(4.0))?;
                u.set(
                    item,
                    "tipText",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("experience")],
                    )?,
                )?;
                u.set(reward, "data", item)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_item_tip_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let level_text = u.coerce(
            if !u.equals(u.get(item, "superCategory")?, Number(4.0)) {
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[
                        u.add(&[
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("equipment_level")],
                            )?,
                            u.text(" - "),
                            u.send(u.get(item, "equipmentLevel")?, "toString", &[])?,
                        ]),
                        u.text("gray"),
                    ],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        );
        let tip = u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[u.get(item, "name")?, u.text("white")],
                )?,
                u.text("\x0a"),
                if u.truth(u.get(item, "rank")?) {
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[
                            u.plus(
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("modified")],
                                )?,
                                u.text("\x0a"),
                            ),
                            u.text("green"),
                        ],
                    )?
                } else {
                    u.text("")
                },
                if u.truth(u.get(item, "ammoText")?) {
                    u.add(&[
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("ammo")],
                        )?,
                        u.text(":\x0a"),
                        u.get(item, "ammoText")?,
                    ])
                } else {
                    u.text("")
                },
                if u.truth(level_text) {
                    u.plus(
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[u.text(" \x0a"), u.text("small")],
                        )?,
                        level_text,
                    )
                } else {
                    u.text("")
                },
            ]),
            Kind::String,
        );
        u.set(item, "tipText", tip)?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_itemsAgreements",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod item_names {
    use super::*;
    pub const ITEM_NAMES: Panel = Panel {
        name: "survarium.item.ItemNames",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("OWN", Kind::Int),
            Field("VIEWED", Kind::Int),
            Field("LOADOUTS", Kind::Int),
            Field("NAME_BYTES", Kind::Int),
            Field("_items", Kind::Reference),
            Field("_loadouts", Kind::Reference),
            Field("_viewed", Kind::Reference),
            Field("_viewedPages", Kind::Reference),
            Field("listener", Kind::Reference),
            Field("loadoutListener", Kind::Reference),
            Method("nameList", name_list),
            Method("renamable", renamable),
            Method("take", take),
            Method("takeOwn", take_own),
            Method("page", page),
            Method("shownIn", shown_in),
            Method("shown", shown),
            Method("loadoutName", loadout_name),
            Method("shownAll", shown_all),
            Method("changedFrom", changed_from),
            Method("given", given),
            Method("guess", guess),
            Method("rename", rename),
            Method("renameLoadout", rename_loadout),
            Method("stampViewed", stamp_viewed),
            Method("stampOwn", stamp_own),
            Method("reset", reset),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn name_list(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.record(&[
            ("server", u.record(&[])),
            ("pending", u.list(&[])),
            ("pages", Null),
        ]))
    }

    fn renamable(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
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
                {
                    let test = Flag(u.equals(u.get(item, "superCategory")?, Number(2.0)));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(item, "superCategory")?, Number(1.0)))
                    }
                }
            }
        })))
    }

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        if ((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing())
        {
            return Ok(Flag(false));
        }
        let place = Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?));
        if ((!u.equals(place, u.get(this, "OWN")?)) && (!u.equals(place, u.get(this, "VIEWED")?)))
            && (!u.equals(place, u.get(this, "LOADOUTS")?))
        {
            return Ok(Flag(false));
        }
        let head = u.send(
            u.string(u.get(u.at(rows, Number(0.0))?, "nickname")?),
            "split",
            &[u.text(";")],
        )?;
        if (u.equals(place, u.get(this, "OWN")?))
            && (u.equals(u.at(head, Number(0.0))?, u.text("N1")))
        {
            u.send(
                this,
                "takeOwn",
                &[u.get(this, "_items")?, rows, head, u.get(this, "listener")?],
            )?;
        } else if (u.equals(place, u.get(this, "LOADOUTS")?))
            && (u.equals(u.at(head, Number(0.0))?, u.text("N3")))
        {
            u.send(
                this,
                "takeOwn",
                &[
                    u.get(this, "_loadouts")?,
                    rows,
                    head,
                    u.get(this, "loadoutListener")?,
                ],
            )?;
        } else if (u.equals(place, u.get(this, "VIEWED")?))
            && (u.equals(u.at(head, Number(0.0))?, u.text("N2")))
        {
            u.set(
                this,
                "_viewedPages",
                u.send(
                    this,
                    "page",
                    &[
                        u.get(this, "_viewedPages")?,
                        rows,
                        Number(f64::from(u.int(u.at(head, Number(1.0))?))),
                        Number(f64::from(u.int(u.at(head, Number(2.0))?))),
                    ],
                )?,
            )?;
            if u.equals(
                Number(f64::from(u.int(u.at(head, Number(1.0))?))),
                Number((f64::from(u.int(u.at(head, Number(2.0))?))) - (1.0)),
            ) {
                u.set(this, "_viewed", u.path(this, &["_viewedPages", "names"])?)?;
                u.set(this, "_viewedPages", Null)?;
            }
        }
        Ok(Flag(true))
    }

    fn take_own(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        let rows = Value::arg(args, 1);
        let head = Value::arg(args, 2);
        let told = Value::arg(args, 3);
        let before: Value;
        u.set(
            list,
            "pages",
            u.send(
                this,
                "page",
                &[
                    u.get(list, "pages")?,
                    rows,
                    Number(f64::from(u.int(u.at(head, Number(2.0))?))),
                    Number(f64::from(u.int(u.at(head, Number(3.0))?))),
                ],
            )?,
        )?;
        u.set(
            u.get(list, "pages")?,
            "kind",
            Number(f64::from(u.int(u.at(head, Number(1.0))?))),
        )?;
        if u.equals(
            Number(f64::from(u.int(u.at(head, Number(2.0))?))),
            Number((f64::from(u.int(u.at(head, Number(3.0))?))) - (1.0)),
        ) {
            before = u.send(this, "shownAll", &[list])?;
            u.set(list, "server", u.path(list, &["pages", "names"])?)?;
            if u.equals(u.path(list, &["pages", "kind"])?, Number(0.0)) {
                u.set(list, "pending", u.list(&[]))?;
            } else if u.equals(u.path(list, &["pages", "kind"])?, Number(1.0)) {
                u.send(u.get(list, "pending")?, "shift", &[])?;
            }
            u.set(list, "pages", Null)?;
            u.send(this, "changedFrom", &[list, before, told])?;
        }
        Ok(Undefined)
    }

    fn page(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut pages = Value::arg(args, 0);
        let rows = Value::arg(args, 1);
        let at = Number(f64::from(u.int(Value::arg(args, 2))));

        if (u.equals(at, Number(0.0))) || (pages.missing()) {
            pages = u.record(&[("names", u.record(&[])), ("kind", Number(0.0))]);
        }
        let mut i = Number(f64::from(u.int(Number(1.0))));
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(pages, "names")?,
                u.string(u.get(u.at(rows, i)?, "place")?),
                u.string(u.get(u.at(rows, i)?, "nickname")?),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(pages)
    }

    fn shown_in(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        let key = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut i = Number(f64::from(u.int(Number(
            (u.number(u.path(list, &["pending", "length"])?)) - (1.0),
        ))));
        while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            if u.equals(u.get(u.at(u.get(list, "pending")?, i)?, "key")?, key) {
                return Ok(u.coerce(
                    if u.equals(
                        u.get(u.at(u.get(list, "pending")?, i)?, "name")?,
                        u.text(""),
                    ) {
                        Null
                    } else {
                        u.get(u.at(u.get(list, "pending")?, i)?, "name")?
                    },
                    Kind::String,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        let name = u.at(u.get(list, "server")?, u.string(key))?;
        Ok(u.coerce(
            if (name.missing()) || (u.equals(name, u.text(""))) {
                Null
            } else {
                u.string(name)
            },
            Kind::String,
        ))
    }

    fn shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(this, "shownIn", &[u.get(this, "_items")?, id])?,
            Kind::String,
        ))
    }

    fn loadout_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let loadout = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(this, "shownIn", &[u.get(this, "_loadouts")?, loadout])?,
            Kind::String,
        ))
    }

    fn shown_all(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);

        let mut key: Value;
        let mut renamed: Value;
        let all = u.record(&[]);
        {
            let iteration_values = u.get(list, "server")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(
                    all,
                    key,
                    u.send(this, "shownIn", &[list, Number(f64::from(u.int(key)))])?,
                )?;
            }
        }
        {
            let iteration_values = u.get(list, "pending")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                renamed = u.at(iteration_values, key_of)?;
                u.put(
                    all,
                    u.string(u.get(renamed, "key")?),
                    u.send(this, "shownIn", &[list, u.get(renamed, "key")?])?,
                )?;
            }
        }
        Ok(all)
    }

    fn changed_from(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        let before = Value::arg(args, 1);
        let told = Value::arg(args, 2);

        let mut key: Value;
        let now = u.send(this, "shownAll", &[list])?;
        let keys = u.list(&[]);
        {
            let iteration_values = now;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if !u.equals(u.at(now, key)?, u.at(before, key)?) {
                    u.send(keys, "push", &[Number(f64::from(u.int(key)))])?;
                }
            }
        }
        {
            let iteration_values = before;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if (!(u.has(key, now))) && (!u.at(before, key)?.missing()) {
                    u.send(keys, "push", &[Number(f64::from(u.int(key)))])?;
                }
            }
        }
        if (u.compare(u.get(keys, "length")?, Number(0.0), Comparison::Greater))
            && (!told.missing())
        {
            u.call(told, &[keys])?;
        }
        Ok(Undefined)
    }

    fn given(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let typed = u.coerce(Value::arg(args, 0), Kind::String);

        let mut name = u.coerce(
            if typed.missing() {
                u.text("")
            } else {
                u.send(
                    typed,
                    "replace",
                    &[u.pattern("^\\s+|\\s+$", "g")?, u.text("")],
                )?
            },
            Kind::String,
        );
        let bytes = u.construct(u.class("ByteArray")?, &[])?;

        while u.compare(u.get(name, "length")?, Number(0.0), Comparison::Greater) {
            u.iteration()?;
            u.set(bytes, "length", Number(0.0))?;
            u.send(bytes, "writeUTFBytes", &[name])?;
            if u.compare(
                u.get(bytes, "length")?,
                u.get(this, "NAME_BYTES")?,
                Comparison::LessEqual,
            ) {
                break;
            }
            name = u.coerce(
                u.send(
                    name,
                    "substr",
                    &[
                        Number(0.0),
                        Number((u.number(u.get(name, "length")?)) - (1.0)),
                    ],
                )?,
                Kind::String,
            );
        }
        Ok(u.coerce(name, Kind::String))
    }

    fn guess(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        let key = Number(f64::from(u.int(Value::arg(args, 1))));
        let typed = u.coerce(Value::arg(args, 2), Kind::String);
        let told = Value::arg(args, 3);

        let renamed = u.record(&[("key", key), ("name", u.send(this, "given", &[typed])?)]);
        let before = u.send(this, "shownAll", &[list])?;
        u.send(u.get(list, "pending")?, "push", &[renamed])?;
        u.send(this, "changedFrom", &[list, before, told])?;
        Ok(renamed)
    }

    fn rename_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let step = Number(f64::from(u.int(Value::arg(args, 0))));

        let was: Value;
        if !u.equals(step, Number(2.0)) {
            return Ok(Undefined);
        }
        let at = Number(f64::from(u.int(u.send(
            u.path(u.class("survarium.item.ItemNames")?, &["_items", "pending"])?,
            "indexOf",
            &[u.get(outer, "renamed")?],
        )?)));
        if !u.equals(at, Number(-1.0)) {
            was = u.send(
                u.class("survarium.item.ItemNames")?,
                "shownAll",
                &[u.get(u.class("survarium.item.ItemNames")?, "_items")?],
            )?;
            u.send(
                u.path(u.class("survarium.item.ItemNames")?, &["_items", "pending"])?,
                "splice",
                &[at, Number(1.0)],
            )?;
            u.send(
                u.class("survarium.item.ItemNames")?,
                "changedFrom",
                &[
                    u.get(u.class("survarium.item.ItemNames")?, "_items")?,
                    was,
                    u.get(u.class("survarium.item.ItemNames")?, "listener")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn rename(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("renamed", Null)]);
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let typed = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(
            scope,
            "renamed",
            u.send(
                this,
                "guess",
                &[u.get(this, "_items")?, id, typed, u.get(this, "listener")?],
            )?,
        )?;
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCallTold",
            &[
                u.bind(scope, rename_callback),
                u.text("srp_rename_item"),
                id,
                u.path(scope, &["renamed", "name"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn rename_loadout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let loadout = Number(f64::from(u.int(Value::arg(args, 0))));
        let typed = u.coerce(Value::arg(args, 1), Kind::String);

        let renamed = u.send(
            this,
            "guess",
            &[
                u.get(this, "_loadouts")?,
                loadout,
                typed,
                u.get(this, "loadoutListener")?,
            ],
        )?;
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "exe",
            &[
                u.text("srp_rename_loadout"),
                loadout,
                u.get(renamed, "name")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn stamp_viewed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut item: Value;
        let mut name: Value;
        let kits = if u.is(value, u.class("Array")?) {
            u.cast(value, u.class("Array")?)
        } else {
            if !value.missing() {
                u.list(&[value])
            } else {
                u.list(&[])
            }
        };
        let mut k = Number(0.0);
        while u.compare(k, u.get(kits, "length")?, Comparison::Less) {
            u.iteration()?;
            {
                let iteration_values = if u.at(kits, k)?.missing() {
                    Null
                } else {
                    u.get(u.at(kits, k)?, "items")?
                };
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    item = u.at(iteration_values, key_of)?;
                    name = u.at(
                        u.get(this, "_viewed")?,
                        u.string(Number(f64::from(
                            u.int(Number(f64::from((u.int(k)).wrapping_shl(8_i32 as u32))))
                                | u.int(Number(f64::from(u.int(u.get(item, "slotId")?)))),
                        ))),
                    )?;
                    if !name.missing() {
                        u.set(item, "srpName", u.string(name))?;
                    }
                }
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        u.set(this, "_viewed", u.record(&[]))?;
        Ok(Undefined)
    }

    fn stamp_own(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kits = Value::arg(args, 0);
        let mut kit: Value;
        let mut copies: Value;
        let mut item: Value;
        let mut copy: Value;
        let mut key: Value;
        {
            let iteration_values = kits;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                kit = u.at(iteration_values, key_of)?;
                if (kit.missing()) || (u.get(kit, "items")?.missing()) {
                    continue;
                }
                copies = u.list(&[]);
                {
                    let iteration_values = u.get(kit, "items")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        item = u.at(iteration_values, key_of)?;
                        copy = u.record(&[]);
                        {
                            let iteration_values = item;
                            for key_of in u.keys(iteration_values)? {
                                u.iteration()?;
                                key = u.coerce(key_of, Kind::String);
                                u.put(copy, key, u.at(item, key)?)?;
                            }
                        }
                        u.set(
                            copy,
                            "srpName",
                            u.send(
                                this,
                                "shown",
                                &[Number(f64::from(u.int(u.get(item, "itemId")?)))],
                            )?,
                        )?;
                        u.send(copies, "push", &[copy])?;
                    }
                }
                u.set(kit, "items", copies)?;
            }
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_items", u.send(this, "nameList", &[])?)?;
        u.set(this, "_loadouts", u.send(this, "nameList", &[])?)?;
        u.set(this, "_viewed", u.record(&[]))?;
        u.set(this, "_viewedPages", Null)?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OWN", Number(2094000000.0))?;
        u.set(this, "VIEWED", u.plus(u.get(this, "OWN")?, Number(1.0)))?;
        u.set(this, "LOADOUTS", u.plus(u.get(this, "OWN")?, Number(2.0)))?;
        u.set(this, "NAME_BYTES", Number(63.0))?;
        u.set(this, "_items", u.send(this, "nameList", &[])?)?;
        u.set(this, "_loadouts", u.send(this, "nameList", &[])?)?;
        u.set(this, "_viewed", u.record(&[]))?;
        Ok(Undefined)
    }
}

pub mod item_renderer_ammo {
    use super::*;
    pub const ITEM_RENDERER_AMMO: Panel = Panel {
        name: "survarium.item.ItemRendererAmmo",
        base: "survarium.controls.ItemRendererBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldCount", Kind::Reference),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.ItemRendererBase",
            "updateData",
            &[],
        )?;
        u.set(
            u.get(this, "textFieldCount")?,
            "text",
            u.path(this, &["_data", "value"])?,
        )?;
        Ok(Undefined)
    }
}

pub mod item_renderer_inv {
    use super::*;
    pub const ITEM_RENDERER_INV: Panel = Panel {
        name: "survarium.item.ItemRendererInv",
        base: "survarium.controls.ItemRendererBase",
        interfaces: &[],
        shared: &[
            Field("OWNED_X", Kind::Number),
            Field("OWNED_Y", Kind::Number),
            Field("OWNED_SIZE", Kind::Number),
            Field("RENAME_RIGHT", Kind::Number),
            Field("RENAME_MIDDLE", Kind::Number),
            Field("RENAME_HEIGHT", Kind::Number),
        ],
        instance: &[
            Field("textName", Kind::Reference),
            Field("brokenIcon", Kind::Reference),
            Field("_scopeBadge", Kind::Reference),
            Field("paintedIcon", Kind::Reference),
            Field("textLevel", Kind::Reference),
            Field("textFieldInfo", Kind::Reference),
            Field("textFieldCount", Kind::Reference),
            Field("sellerIcon", Kind::Reference),
            Field("labelCost", Kind::Reference),
            Field("damageIndicator", Kind::Reference),
            Field("bundleBackground", Kind::Reference),
            Field("bottomBackground", Kind::Reference),
            Field("equippedSprite", Kind::Reference),
            Field("equippedBorder", Kind::Reference),
            Field("_ownedMark", Kind::Reference),
            Field("_rename", Kind::Reference),
            Method("updateOwnedMark", update_owned_mark),
            Method("updateRename", update_rename),
            Read("renameIcon", get_rename_icon),
            Method("renameHit", rename_hit),
            Method("updateScopeBadge", update_scope_badge),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("updateState", update_state),
            Method("cleanData", clean_data),
            Method("updateData", update_data),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn update_owned_mark(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(show)) {
            if u.truth(u.get(this, "_ownedMark")?) {
                u.set(u.get(this, "_ownedMark")?, "visible", Flag(false))?;
            }
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_ownedMark")?)) {
            u.set(this, "_ownedMark", u.construct(u.class("Shape")?, &[])?)?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "beginFill",
                &[Number(0.0), Number(0.6)],
            )?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.item.ItemRendererInv")?, "OWNED_SIZE")?,
                    u.get(u.class("survarium.item.ItemRendererInv")?, "OWNED_SIZE")?,
                ],
            )?;
            u.send(u.path(this, &["_ownedMark", "graphics"])?, "endFill", &[])?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "lineStyle",
                &[Number(2.5), Number(11790999.0)],
            )?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "moveTo",
                &[Number(4.0), Number(9.5)],
            )?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "lineTo",
                &[Number(7.5), Number(13.0)],
            )?;
            u.send(
                u.path(this, &["_ownedMark", "graphics"])?,
                "lineTo",
                &[Number(14.0), Number(5.0)],
            )?;
            u.set(
                u.get(this, "_ownedMark")?,
                "x",
                u.get(u.class("survarium.item.ItemRendererInv")?, "OWNED_X")?,
            )?;
            u.set(
                u.get(this, "_ownedMark")?,
                "y",
                u.get(u.class("survarium.item.ItemRendererInv")?, "OWNED_Y")?,
            )?;
            u.send(this, "addChild", &[u.get(this, "_ownedMark")?])?;
        }
        u.set(u.get(this, "_ownedMark")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn update_rename(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Flag(u.truth(Value::arg(args, 0)));
        let button: Value;
        let mut bounds: Value;
        if u.get(this, "_rename")?.missing() {
            if !(u.truth(show)) {
                return Ok(Undefined);
            }
            button = u.construct(u.class("BtnRenameProfile")?, &[])?;
            u.set(this, "_rename", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(u.get(this, "_rename")?, "addChild", &[button])?;
            u.set(u.get(this, "_rename")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_rename")?, "mouseChildren", Flag(false))?;
            bounds = u.send(button, "getBounds", &[u.get(this, "_rename")?])?;
            if u.compare(
                u.get(bounds, "height")?,
                u.get(u.class("survarium.item.ItemRendererInv")?, "RENAME_HEIGHT")?,
                Comparison::Greater,
            ) {
                u.set(
                    button,
                    "scaleX",
                    u.set(
                        button,
                        "scaleY",
                        Number(
                            (u.number(u.get(
                                u.class("survarium.item.ItemRendererInv")?,
                                "RENAME_HEIGHT",
                            )?)) / (u.number(u.get(bounds, "height")?)),
                        ),
                    )?,
                )?;
                bounds = u.send(button, "getBounds", &[u.get(this, "_rename")?])?;
            }
            {
                let target_obj = button;
                u.set(
                    target_obj,
                    "x",
                    Number(
                        (u.number(u.get(target_obj, "x")?)) - (u.number(u.get(bounds, "right")?)),
                    ),
                )?
            };
            {
                let target_obj = button;
                u.set(
                    target_obj,
                    "y",
                    Number(
                        (u.number(u.get(target_obj, "y")?))
                            - (u.number(u.plus(
                                u.get(bounds, "top")?,
                                Number((u.number(u.get(bounds, "height")?)) / (2.0)),
                            ))),
                    ),
                )?
            };
            u.set(
                u.get(this, "_rename")?,
                "x",
                u.get(u.class("survarium.item.ItemRendererInv")?, "RENAME_RIGHT")?,
            )?;
            u.set(
                u.get(this, "_rename")?,
                "y",
                u.get(u.class("survarium.item.ItemRendererInv")?, "RENAME_MIDDLE")?,
            )?;
            u.set(u.get(this, "_rename")?, "alpha", Number(0.5))?;
            u.send(this, "addChild", &[u.get(this, "_rename")?])?;
        }
        u.set(u.get(this, "_rename")?, "visible", show)?;
        Ok(Undefined)
    }

    fn get_rename_icon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_rename")
    }

    fn rename_hit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage_x = Number(u.number(Value::arg(args, 0)));
        let stage_y = Number(u.number(Value::arg(args, 1)));
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!u.get(this, "_rename")?.missing());
                if !u.truth(test) {
                    test
                } else {
                    u.path(this, &["_rename", "visible"])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.send(
                    u.get(this, "_rename")?,
                    "hitTestPoint",
                    &[stage_x, stage_y, Flag(false)],
                )?
            }
        })))
    }

    fn update_scope_badge(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let show = Flag(u.truth(Value::arg(args, 1)));

        if (u.truth(u.get(this, "_scopeBadge")?))
            && (u.truth(u.path(this, &["_scopeBadge", "parent"])?))
        {
            u.send(
                u.path(this, &["_scopeBadge", "parent"])?,
                "removeChild",
                &[u.get(this, "_scopeBadge")?],
            )?;
        }
        u.set(this, "_scopeBadge", Null)?;
        if (!(u.truth(show))) || (!(u.truth(u.get(item, "isWeapon")?))) {
            return Ok(Undefined);
        }
        let scope_ = u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "attachedScope",
            &[item],
        )?;
        if (!(u.truth(scope_))) || (!(u.truth(u.get(scope_, "icon")?))) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_scopeBadge",
            u.send(
                u.cast(u.get(scope_, "icon")?, u.class("survarium.core.Icon")?),
                "clone",
                &[],
            )?,
        )?;
        u.set(u.get(this, "_scopeBadge")?, "scaleX", Number(0.4))?;
        u.set(u.get(this, "_scopeBadge")?, "scaleY", Number(0.4))?;
        u.set(
            u.get(this, "_scopeBadge")?,
            "x",
            Number(
                (u.number(u.plus(
                    u.path(this, &["paintedIcon", "x"])?,
                    u.path(this, &["paintedIcon", "width"])?,
                ))) - (u.number(u.path(this, &["_scopeBadge", "width"])?)),
            ),
        )?;
        u.set(
            u.get(this, "_scopeBadge")?,
            "y",
            Number(
                (u.number(u.plus(
                    u.path(this, &["paintedIcon", "y"])?,
                    u.path(this, &["paintedIcon", "height"])?,
                ))) - (u.number(u.path(this, &["_scopeBadge", "height"])?)),
            ),
        )?;
        u.set(u.get(this, "_scopeBadge")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "_scopeBadge")?, "mouseChildren", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_scopeBadge")?])?;
        u.set(u.get(this, "paintedIcon")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ItemRendererBase", "configUI", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ItemRendererBase", "draw", &[])?;
        Ok(Undefined)
    }

    fn update_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_state = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));

        let content_alpha = Number(u.number(if u.equals(item_state, Number(0.0)) {
            Number(1.0)
        } else {
            Number(0.6)
        }));
        if u.truth(u.get(this, "iconRenderer")?) {
            u.set(
                u.get(this, "iconRenderer")?,
                "alpha",
                if u.equals(item_state, Number(2.0)) {
                    Number(0.6)
                } else {
                    Number(1.0)
                },
            )?;
        }
        u.set(u.get(this, "textName")?, "alpha", content_alpha)?;
        u.set(u.get(this, "brokenIcon")?, "alpha", content_alpha)?;
        u.set(u.get(this, "paintedIcon")?, "alpha", content_alpha)?;
        u.set(u.get(this, "textLevel")?, "alpha", content_alpha)?;
        u.set(u.get(this, "textFieldInfo")?, "alpha", content_alpha)?;
        u.set(u.get(this, "textFieldCount")?, "alpha", content_alpha)?;
        u.set(u.get(this, "sellerIcon")?, "alpha", content_alpha)?;
        u.set(u.get(this, "labelCost")?, "alpha", content_alpha)?;
        u.set(u.get(this, "damageIndicator")?, "alpha", content_alpha)?;
        u.set(u.get(this, "equippedSprite")?, "alpha", content_alpha)?;
        u.set(u.get(this, "equippedBorder")?, "alpha", content_alpha)?;
        if u.truth(u.get(this, "_loadoutBadge")?) {
            u.set(u.get(this, "_loadoutBadge")?, "alpha", content_alpha)?;
        }
        if u.truth(u.get(this, "_ownedMark")?) {
            u.set(u.get(this, "_ownedMark")?, "alpha", content_alpha)?;
        }
        if u.truth(u.get(this, "_rename")?) {
            u.set(
                u.get(this, "_rename")?,
                "alpha",
                if u.equals(item_state, Number(0.0)) {
                    Number(1.0)
                } else {
                    Number(0.5)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn clean_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.ItemRendererBase",
            "cleanData",
            &[],
        )?;
        u.send(
            u.class("survarium.upgrade.ReticlePreview")?,
            "badge",
            &[this, Null, Number(0.0), Number(0.0), Number(0.0)],
        )?;
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let name_color: Value;

        let item = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
        u.base_send(
            this,
            "survarium.controls.ItemRendererBase",
            "updateData",
            &[],
        )?;
        let is_stack = Flag(u.truth(u.get(item, "isStack")?));
        let is_shop_item = Flag(u.truth({
            let test = Flag(u.equals(u.get(item, "descriptor")?, Number(200.0)));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(item, "descriptor")?, Number(300.0)))
            }
        }));
        let is_owned_item = Flag(u.truth({
            let test = Flag(!(u.truth(is_stack)));
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(is_shop_item)))
            }
        }));
        let trying = Flag(u.truth(u.get(u.class("survarium.range.RangeSandbox")?, "tryingItems")?));
        let show_price = Flag(u.truth({
            let test = is_shop_item;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(trying)))
            }
        }));
        u.send(
            u.class("survarium.upgrade.ReticlePreview")?,
            "badge",
            &[
                this,
                if u.truth(is_owned_item) {
                    u.get(item, "reticle")?
                } else {
                    Null
                },
                Number(155.0),
                Number(76.0),
                Number(36.0),
            ],
        )?;
        u.set(
            u.get(this, "bundleBackground")?,
            "visible",
            u.get(item, "fromBundle")?,
        )?;
        u.set(u.get(this, "textName")?, "fittedText", u.get(item, "name")?)?;
        if u.truth(u.get(item, "rank")?) {
            if u.equals(u.get(item, "rank")?, Number(1.0)) {
                name_color = Number(f64::from(u.int(Number(6131619.0)) as u32));
            } else if u.equals(u.path(this, &["_data", "rank"])?, Number(2.0)) {
                name_color = Number(f64::from(u.int(Number(8301155.0)) as u32));
            } else {
                name_color = Number(f64::from(u.int(Number(15709443.0)) as u32));
            }
        } else {
            name_color = Number(f64::from(u.int(Number(13421772.0)) as u32));
        }
        u.set(
            u.path(this, &["textName", "textField"])?,
            "textColor",
            name_color,
        )?;
        u.set(
            u.get(this, "textLevel")?,
            "text",
            u.send(u.get(item, "equipmentLevel")?, "toString", &[])?,
        )?;
        u.set(u.get(this, "textLevel")?, "visible", {
            let test = {
                let test = Flag(!(u.truth(trying)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(item, "equipmentLevel")?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(item, "superCategory")?, Number(4.0)))
            }
        })?;
        u.set(u.get(this, "sellerIcon")?, "visible", {
            let test = Flag(!(u.truth(trying)));
            if !u.truth(test) {
                test
            } else {
                Flag(u.truth(u.get(item, "sellerIcon")?))
            }
        })?;
        if u.truth(u.path(this, &["sellerIcon", "numChildren"])?) {
            u.send(u.get(this, "sellerIcon")?, "removeChildAt", &[Number(0.0)])?;
        }
        if u.truth(u.path(this, &["sellerIcon", "visible"])?) {
            u.send(
                u.get(this, "sellerIcon")?,
                "addChild",
                &[u.get(item, "sellerIcon")?],
            )?;
        }
        u.set(
            u.get(this, "textLevel")?,
            "x",
            if u.truth(u.path(this, &["sellerIcon", "numChildren"])?) {
                Number(24.0)
            } else {
                u.path(this, &["sellerIcon", "x"])?
            },
        )?;
        if u.truth(is_owned_item) {
            u.set(
                u.get(this, "textFieldInfo")?,
                "visible",
                u.get(u.class("MainScene")?, "showDebugInfo")?,
            )?;
            if u.truth(u.path(this, &["textFieldInfo", "visible"])?) {
                u.set(
                    u.get(this, "textFieldInfo")?,
                    "text",
                    u.send(u.get(item, "itemId")?, "toString", &[])?,
                )?;
            }
            u.set(
                u.get(this, "equippedSprite")?,
                "visible",
                u.get(item, "equipped")?,
            )?;
            u.set(
                u.get(this, "equippedBorder")?,
                "visible",
                u.get(item, "equipped")?,
            )?;
            u.set(u.get(this, "brokenIcon")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "paintedIcon")?,
                "visible",
                u.get(item, "hasUpgrades")?,
            )?;
            u.send(this, "updateScopeBadge", &[item, Flag(true)])?;
            u.send(
                this,
                "updateLoadoutBadge",
                &[
                    u.get(item, "itemId")?,
                    Flag(true),
                    u.get(this, "textFieldCount")?,
                    u.get(this, "textFieldInfo")?,
                ],
            )?;
            u.send(
                this,
                "updateRename",
                &[{
                    let test = {
                        let test = {
                            let test = Flag(!(u.truth(trying)));
                            if !u.truth(test) {
                                test
                            } else {
                                u.send(u.class("survarium.item.ItemNames")?, "renamable", &[item])?
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.get(item, "descriptor")?, Number(100.0)))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(u.get(item, "itemId")?, Number(0.0), Comparison::Greater))
                    }
                }],
            )?;
            u.set(u.get(this, "damageIndicator")?, "visible", Flag(false))?;
        } else {
            u.set(u.get(this, "textFieldInfo")?, "visible", Flag(false))?;
            u.set(u.get(this, "equippedSprite")?, "visible", Flag(false))?;
            u.set(u.get(this, "equippedBorder")?, "visible", Flag(false))?;
            u.set(u.get(this, "brokenIcon")?, "visible", Flag(false))?;
            u.set(u.get(this, "paintedIcon")?, "visible", Flag(false))?;
            u.send(this, "updateScopeBadge", &[item, Flag(false)])?;
            u.send(
                this,
                "updateLoadoutBadge",
                &[
                    u.get(item, "itemId")?,
                    {
                        let test = is_stack;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!(u.truth(is_shop_item)))
                        }
                    },
                    u.get(this, "textFieldCount")?,
                    u.get(this, "textFieldInfo")?,
                ],
            )?;
            u.send(this, "updateRename", &[Flag(false)])?;
            u.set(u.get(this, "damageIndicator")?, "visible", Flag(false))?;
        }
        if u.truth(show_price) {
            u.set(u.get(this, "labelCost")?, "visible", Flag(true))?;
            u.set(
                u.path(this, &["labelCost", "textField"])?,
                "textColor",
                Number(11252921.0),
            )?;
            u.set(u.get(this, "labelCost")?, "cost", u.get(item, "cost")?)?;
        } else {
            u.set(u.get(this, "labelCost")?, "visible", Flag(false))?;
        }
        u.send(
            this,
            "updateOwnedMark",
            &[{
                let test = {
                    let test = show_price;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(item, "descriptor")?, Number(200.0)))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.send(
                        u.class("survarium.controls.InventoryList")?,
                        "owned",
                        &[u.get(item, "dictId")?],
                    )?
                }
            }],
        )?;
        if (u.truth(is_stack)) && (!(u.truth(is_shop_item))) {
            u.set(u.get(this, "textFieldCount")?, "visible", Flag(true))?;
            u.set(
                u.get(this, "textFieldCount")?,
                "text",
                u.plus(u.text("x"), u.get(item, "value")?),
            )?;
        } else {
            u.set(u.get(this, "textFieldCount")?, "visible", Flag(false))?;
        }
        if u.truth(u.get(this, "bottomBackground")?) {
            u.set(
                u.get(this, "bottomBackground")?,
                "height",
                if u.truth(show_price) {
                    Number(54.0)
                } else {
                    Number(34.0)
                },
            )?;
            u.set(
                u.get(this, "bottomBackground")?,
                "y",
                if u.truth(show_price) {
                    Number(75.0)
                } else {
                    Number(95.0)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OWNED_X", Number(158.0))?;
        u.set(this, "OWNED_Y", Number(6.0))?;
        u.set(this, "OWNED_SIZE", Number(18.0))?;
        u.set(this, "RENAME_RIGHT", Number(175.0))?;
        u.set(this, "RENAME_MIDDLE", Number(111.5))?;
        u.set(this, "RENAME_HEIGHT", Number(21.0))?;
        Ok(Undefined)
    }
}

pub mod item_renderer_reward {
    use super::*;
    pub const ITEM_RENDERER_REWARD: Panel = Panel {
        name: "survarium.item.ItemRendererReward",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_textFieldFormat", Kind::Reference),
            Field("iconRenderer", Kind::Reference),
            Field("textField", Kind::Reference),
            Write("data", set_data),
            Read("data", get_data),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        u.set(
            this,
            "_textFieldFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        u.send(
            u.class("scaleform.gfx.TextFieldEx")?,
            "setVerticalAlign",
            &[u.get(this, "textField")?, u.text("center")],
        )?;
        u.set(u.get(this, "iconRenderer")?, "center", Flag(true))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if u.truth(u.get(this, "_data")?) {
                u.set(this, "visible", Flag(true))?;
                u.send(this, "updateData", &[])?;
            } else {
                u.set(this, "visible", Flag(false))?;
                u.set(u.get(this, "iconRenderer")?, "content", Null)?;
            }
        }
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let is_money: Value;
        let is_voucher: Value;
        u.set(
            u.get(this, "iconRenderer")?,
            "content",
            if u.truth(u.path(this, &["_data", "icon"])?) {
                u.send(
                    u.cast(
                        u.path(this, &["_data", "icon"])?,
                        u.class("survarium.core.Icon")?,
                    ),
                    "clone",
                    &[],
                )?
            } else {
                Null
            },
        )?;
        if !(u.truth(u.path(this, &["_data", "isStack"])?)) {
            u.set(
                u.get(this, "_textFieldFormat")?,
                "align",
                u.get(u.class("TextFormatAlign")?, "CENTER")?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFieldFormat")?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            u.set(u.get(this, "textField")?, "textColor", Number(10137262.0))?;
        } else {
            is_money = Flag(u.equals(u.path(this, &["_data", "category"])?, Number(28.0)));
            is_voucher = Flag(u.equals(u.path(this, &["_data", "superCategory"])?, Number(4.0)));
            u.set(
                u.get(this, "_textFieldFormat")?,
                "align",
                if u.truth(is_voucher) {
                    u.get(u.class("TextFormatAlign")?, "CENTER")?
                } else {
                    u.get(u.class("TextFormatAlign")?, "RIGHT")?
                },
            )?;
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFieldFormat")?,
            )?;
            if u.truth(is_money) {
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.send(
                        u.class("survarium.Util")?,
                        "getMoneyString",
                        &[u.path(this, &["_data", "value"])?],
                    )?,
                )?;
            } else {
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    if u.truth(is_voucher) {
                        u.add(&[
                            u.send(
                                u.class("survarium.Util")?,
                                "getMoneyString",
                                &[u.path(this, &["_data", "value"])?],
                            )?,
                            u.text(" "),
                            u.string(u.path(this, &["_data", "name"])?),
                        ])
                    } else {
                        u.plus(
                            u.text("x"),
                            u.send(
                                u.class("survarium.Util")?,
                                "getMoneyString",
                                &[u.path(this, &["_data", "value"])?],
                            )?,
                        )
                    },
                )?;
            }
            u.set(
                u.get(this, "textField")?,
                "textColor",
                if u.truth(is_voucher) {
                    Number(10137262.0)
                } else {
                    Number(13162969.0)
                },
            )?;
        }
        Ok(Undefined)
    }
}

pub mod item_renderer_unlocked {
    use super::*;
    pub const ITEM_RENDERER_UNLOCKED: Panel = Panel {
        name: "survarium.item.ItemRendererUnlocked",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconRenderer", Kind::Reference),
            Field("textField", Kind::Reference),
            Write("data", set_data),
            Read("data", get_data),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        u.set(u.get(this, "iconRenderer")?, "center", Flag(true))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if u.truth(u.get(this, "_data")?) {
                u.set(this, "visible", Flag(true))?;
                u.send(this, "updateData", &[])?;
            } else {
                u.set(this, "visible", Flag(false))?;
                u.set(u.get(this, "iconRenderer")?, "content", Null)?;
            }
        }
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "iconRenderer")?,
            "content",
            if u.truth(u.path(this, &["_data", "icon"])?) {
                u.send(
                    u.cast(
                        u.path(this, &["_data", "icon"])?,
                        u.class("survarium.core.Icon")?,
                    ),
                    "clone",
                    &[],
                )?
            } else {
                Null
            },
        )?;
        u.set(
            u.get(this, "textField")?,
            "text",
            u.path(this, &["_data", "name"])?,
        )?;
        u.set(u.get(this, "textField")?, "textColor", Number(10137262.0))?;
        Ok(Undefined)
    }
}

pub mod list_item {
    use super::*;
    pub const LIST_ITEM: Panel = Panel {
        name: "survarium.item.ListItem",
        base: "survarium.controls.ListItemBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("itemRenderer", Kind::Reference),
            Field("contentCanvas", Kind::Any),
            Read("data", get_data),
            Write("data", set_data),
            Write("selected", set_selected),
            Method("configUI", config_ui),
            Method("toString", to_string),
            Method("updateSlot", update_slot),
            Method("updateSlotState", update_slot_state),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "survarium.controls.ListItemBase", "selected", value)?;
        u.send(this, "invalidateState", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ListItemBase", "configUI", &[])?;
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[ListItem "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_item_data = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
        if u.truth(u.get(this, "contentCanvas")?) {
            u.set(u.get(this, "contentCanvas")?, "visible", Flag(false))?;
        }
        if u.truth(u.get(this, "itemRenderer")?) {
            u.set(u.get(this, "itemRenderer")?, "data", v_item_data)?;
            u.send(u.get(this, "itemRenderer")?, "invalidateData", &[])?;
            u.send(u.get(this, "itemRenderer")?, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn update_slot_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "itemRenderer")?) {
            u.set(
                u.get(this, "itemRenderer")?,
                "alpha",
                if (u.truth(u.get(this, "_selected")?))
                    || (u.equals(u.get(this, "_state")?, u.text("over")))
                {
                    Number(1.0)
                } else {
                    Number(0.7)
                },
            )?;
            u.set(
                u.get(this, "itemRenderer")?,
                "scaleX",
                u.set(
                    u.get(this, "itemRenderer")?,
                    "scaleY",
                    if u.truth(u.get(this, "selected")?) {
                        Number(1.0)
                    } else {
                        Number(0.8)
                    },
                )?,
            )?;
            u.set(
                u.get(this, "itemRenderer")?,
                "x",
                u.set(
                    u.get(this, "itemRenderer")?,
                    "y",
                    if u.truth(u.get(this, "selected")?) {
                        Number(0.0)
                    } else {
                        Number(20.0)
                    },
                )?,
            )?;
            u.set(
                u.get(this, "itemRenderer")?,
                "y",
                if u.equals(u.get(this, "_state")?, u.text("down")) {
                    Number(1.0)
                } else {
                    Number(0.0)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "visible", Flag(!u.get(this, "_data")?.missing()))?;
        u.base_send(this, "survarium.controls.ListItemBase", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            u.send(this, "updateSlotState", &[])?;
        }
        u.set(this, "mouseChildren", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.ListItemBase", &[])?;
        u.set(this, "tooltipRendererName", u.text("SrvItemHintRednerer"))?;
        Ok(Undefined)
    }
}

pub mod modification_rolls {
    use super::*;
    pub const MODIFICATION_ROLLS: Panel = Panel {
        name: "survarium.item.ModificationRolls",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("byProperty", Kind::Reference),
            Method("kindsShowing", kinds_showing),
            Method("valuesOf", values_of),
            Method("rollsOf", rolls_of),
            Field("EPSILON", Kind::Number),
            Method("value", value),
            Method("isBest", is_best),
            Field("HOLDING", Kind::Reference),
            Method("holds", holds),
            Method("isMost", is_most),
            Method("reaches", reaches),
            Method("style", style),
            Method("styleOn", style_on),
            Method("isBooster", is_booster),
            Method("plainStyle", plain_style),
            Method("styleOf", style_of),
            Method("format", format),
            Method("signed", signed),
            Method("postfixOf", postfix_of),
            Method("kindsOf", kinds_of),
            Method("steps", steps),
            Method("withRange", with_range),
            Method("explain", explain),
            Method("rangeTip", range_tip),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn kinds_showing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let kinds: Value;
        let mut kind: Value;
        if !(u.truth(u.get(this, "byProperty")?)) {
            u.set(this, "byProperty", u.record(&[]))?;
            kinds = u.list(&[]);
            {
                let iteration_values = u.get(u.class("survarium.data.RollKinds")?, "prop")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    kind = u.coerce(key_of, Kind::String);
                    u.send(kinds, "push", &[Number(f64::from(u.int(kind)))])?;
                }
            }
            u.send(kinds, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
            {
                let iteration_values = kinds;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    kind = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                    if !(u.truth(u.at(
                        u.get(this, "byProperty")?,
                        u.at(u.get(u.class("survarium.data.RollKinds")?, "prop")?, kind)?,
                    )?)) {
                        u.put(
                            u.get(this, "byProperty")?,
                            u.at(u.get(u.class("survarium.data.RollKinds")?, "prop")?, kind)?,
                            u.list(&[]),
                        )?;
                    }
                    u.send(
                        u.at(
                            u.get(this, "byProperty")?,
                            u.at(u.get(u.class("survarium.data.RollKinds")?, "prop")?, kind)?,
                        )?,
                        "push",
                        &[u.send(this, "valuesOf", &[kind])?],
                    )?;
                }
            }
        }
        Ok(
            if u.truth(u.at(u.get(this, "byProperty")?, u.string(prop_id))?) {
                u.at(u.get(this, "byProperty")?, u.string(prop_id))?
            } else {
                u.list(&[])
            },
        )
    }

    fn values_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kind = u.coerce(Value::arg(args, 0), Kind::String);

        let mut text: Value;
        let values = u.list(&[]);
        {
            let iteration_values = u.send(
                u.string(u.at(u.get(u.class("survarium.data.RollKinds")?, "values")?, kind)?),
                "split",
                &[u.text(" ")],
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                text = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(values, "push", &[Number(u.number(text))])?;
            }
        }
        Ok(values)
    }

    fn rolls_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));

        let mut values: Value;
        let mut i: Value;
        let kinds = u.send(this, "kindsShowing", &[prop_id])?;
        {
            let iteration_values = kinds;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                values = u.at(iteration_values, key_of)?;
                i = Number(0.0);
                while u.compare(i, u.get(values, "length")?, Comparison::Less) {
                    u.iteration()?;
                    if u.compare(
                        u.send(
                            u.class("Math")?,
                            "abs",
                            &[Number((u.number(u.at(values, i)?)) - (u.number(value)))],
                        )?,
                        u.get(this, "EPSILON")?,
                        Comparison::Less,
                    ) {
                        return Ok(values);
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        Ok(if u.truth(u.get(kinds, "length")?) {
            u.at(kinds, Number(0.0))?
        } else {
            Null
        })
    }

    fn value(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let prop = Value::arg(args, 0);

        let mut number = Number(u.number(u.get(prop, "prop_value")?));
        if u.truth(u.builtin(Builtin::IsNan, &[number])?) {
            number = Number(u.number(u.send(
                u.class("survarium.Util")?,
                "stringToNumber",
                &[u.string(u.get(prop, "prop_value")?)],
            )?));
        }
        Ok(Number(u.number(number)))
    }

    fn is_best(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));

        let rolls = u.send(this, "rollsOf", &[prop_id, value])?;
        if u.truth(u.send(this, "holds", &[prop_id])?) {
            return Ok(Flag(u.truth({
                let test = Flag(!rolls.missing());
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.send(
                            u.class("Math")?,
                            "abs",
                            &[Number(
                                (u.number(value))
                                    - (u.number(u.at(
                                        rolls,
                                        Number((u.number(u.get(rolls, "length")?)) - (1.0)),
                                    )?)),
                            )],
                        )?,
                        u.get(this, "EPSILON")?,
                        Comparison::Less,
                    ))
                }
            })));
        }
        if !(u.truth(rolls)) {
            return Ok(Flag(u.truth(u.send(this, "isMost", &[prop_id, value])?)));
        }
        Ok(Flag(u.truth(u.send(
            this,
            "reaches",
            &[
                value,
                u.at(rolls, Number((u.number(u.get(rolls, "length")?)) - (1.0)))?,
            ],
        )?)))
    }

    fn holds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut held: Value;
        {
            let iteration_values = u.get(this, "HOLDING")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                held = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                if u.equals(held, prop_id) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn is_most(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));

        let mut row: Value;
        let mut given: Value;
        let mut known = Flag(false);
        {
            let iteration_values = u.get(u.class("survarium.data.RollRows")?, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                given = Number(u.number(u.get(row, "value")?));
                if (!u.equals(
                    Number(f64::from(u.int(u.get(row, "prop")?) as u32)),
                    prop_id,
                )) || (u.compare(
                    Number((u.number(given)) * (u.number(value))),
                    Number(0.0),
                    Comparison::LessEqual,
                )) {
                    continue;
                }
                if u.compare(
                    u.send(u.class("Math")?, "abs", &[given])?,
                    u.plus(
                        u.send(u.class("Math")?, "abs", &[value])?,
                        u.get(this, "EPSILON")?,
                    ),
                    Comparison::Greater,
                ) {
                    return Ok(Flag(false));
                }
                known = Flag(true);
            }
        }
        Ok(Flag(u.truth(known)))
    }

    fn reaches(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let best = Number(u.number(Value::arg(args, 1)));
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                Number((u.number(value)) * (u.number(best))),
                Number(0.0),
                Comparison::Greater,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.send(u.class("Math")?, "abs", &[value])?,
                    Number(
                        (u.number(u.send(u.class("Math")?, "abs", &[best])?))
                            - (u.number(u.get(this, "EPSILON")?)),
                    ),
                    Comparison::GreaterEqual,
                ))
            }
        })))
    }

    fn style(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let value = Number(u.number(Value::arg(args, 2)));
        Ok(u.coerce(
            u.send(
                this,
                "styleOf",
                &[
                    description,
                    value,
                    u.send(this, "isBest", &[prop_id, value])?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn style_on(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let description = Value::arg(args, 1);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let value = Number(u.number(Value::arg(args, 3)));
        Ok(u.coerce(
            u.send(
                this,
                "styleOf",
                &[description, value, {
                    let test = u.send(this, "isBooster", &[item])?;
                    if u.truth(test) {
                        test
                    } else {
                        u.send(this, "isBest", &[prop_id, value])?
                    }
                }],
            )?,
            Kind::String,
        ))
    }

    fn is_booster(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(
            u.equals(u.get(item, "quickSlotItemSize")?, Number(2.0)),
        ))
    }

    fn plain_style(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let value = Number(u.number(Value::arg(args, 1)));
        Ok(u.coerce(
            u.send(this, "styleOf", &[description, value, Flag(false)])?,
            Kind::String,
        ))
    }

    fn style_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let value = Number(u.number(Value::arg(args, 1)));
        let best = Flag(u.truth(Value::arg(args, 2)));

        let good = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(u.get(description, "direction")?, Number(0.0)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(value, Number(0.0), Comparison::Less))
                }
            };
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(u.get(description, "direction")?, Number(1.0)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(value, Number(0.0), Comparison::Greater))
                    }
                }
            }
        }));
        if !(u.truth(good)) {
            return Ok(u.text("red"));
        }
        Ok(u.coerce(
            if u.truth(best) {
                u.text("gold")
            } else {
                u.text("green")
            },
            Kind::String,
        ))
    }

    fn format(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let value = Number(u.number(Value::arg(args, 1)));
        Ok(u.coerce(
            u.plus(
                u.send(this, "signed", &[description, value])?,
                u.send(this, "postfixOf", &[description])?,
            ),
            Kind::String,
        ))
    }

    fn signed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let value = Number(u.number(Value::arg(args, 1)));

        let add = Flag(u.equals(u.get(description, "modifier_type")?, Number(0.0)));
        Ok(u.coerce(
            u.plus(
                if u.compare(value, Number(0.0), Comparison::GreaterEqual) {
                    u.text("+")
                } else {
                    u.text("")
                },
                u.send(
                    u.class("survarium.Util")?,
                    "fixed",
                    &[
                        if u.truth(add) {
                            value
                        } else {
                            Number((u.number(value)) * (100.0))
                        },
                        Number(2.0),
                    ],
                )?,
            ),
            Kind::String,
        ))
    }

    fn postfix_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);

        let postfix = u.coerce(
            if u.equals(u.get(description, "modifier_type")?, Number(0.0)) {
                u.get(description, "postfix")?
            } else {
                u.text("%")
            },
            Kind::String,
        );
        Ok(u.coerce(
            if u.truth(postfix) {
                postfix
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn kinds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut kind: Value;
        let mut row: Value;
        let cell = u.coerce(
            u.at(
                u.get(u.class("survarium.data.ItemRolls")?, "kinds")?,
                u.string(dict_id),
            )?,
            Kind::String,
        );
        let rows = u.record(&[]);
        let kinds = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(u.class("survarium.data.BonusOrder")?, &["lines", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.put(
                rows,
                u.get(
                    u.at(u.get(u.class("survarium.data.BonusOrder")?, "lines")?, i)?,
                    "prop",
                )?,
                u.record(&[
                    ("rank", i),
                    (
                        "group",
                        u.get(
                            u.at(u.get(u.class("survarium.data.BonusOrder")?, "lines")?, i)?,
                            "group",
                        )?,
                    ),
                ]),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        {
            let iteration_values = if u.truth(cell) {
                u.send(cell, "split", &[u.text(" ")])?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                kind = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                row = u.at(
                    rows,
                    Number(f64::from(
                        u.int(u.at(u.get(u.class("survarium.data.RollKinds")?, "prop")?, kind)?)
                            as u32,
                    )),
                )?;
                u.send(
                    kinds,
                    "push",
                    &[u.record(&[
                        ("kind", Number(f64::from(u.int(kind)))),
                        (
                            "prop_id",
                            Number(f64::from(u.int(
                                u.at(u.get(u.class("survarium.data.RollKinds")?, "prop")?, kind)?,
                            ) as u32)),
                        ),
                        (
                            "icon",
                            Number(f64::from(u.int(
                                u.at(u.get(u.class("survarium.data.RollKinds")?, "icon")?, kind)?,
                            ) as u32)),
                        ),
                        ("values", u.send(this, "valuesOf", &[kind])?),
                        (
                            "group",
                            if u.truth(row) {
                                Number(f64::from(u.int(u.get(row, "group")?)))
                            } else {
                                u.get(u.class("int")?, "MAX_VALUE")?
                            },
                        ),
                        (
                            "rank",
                            if u.truth(row) {
                                Number(f64::from(u.int(u.get(row, "rank")?)))
                            } else {
                                u.path(u.class("survarium.data.BonusOrder")?, &["lines", "length"])?
                            },
                        ),
                    ])],
                )?;
            }
        }
        u.send(
            kinds,
            "sortOn",
            &[
                u.list(&[u.text("group"), u.text("rank"), u.text("kind")]),
                u.get(u.class("Array")?, "NUMERIC")?,
            ],
        )?;
        Ok(kinds)
    }

    fn steps(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let values = Value::arg(args, 1);
        let rolled = Number(u.number(Value::arg(args, 2)));

        let mut text: Value;

        let parts = u.list(&[]);
        let mut marked = Flag(false);
        let mut i = Number(0.0);
        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            text = u.coerce(
                u.plus(
                    u.send(this, "signed", &[description, u.at(values, i)?])?,
                    if u.equals(i, Number((u.number(u.get(values, "length")?)) - (1.0))) {
                        u.send(this, "postfixOf", &[description])?
                    } else {
                        u.text("")
                    },
                ),
                Kind::String,
            );
            if (!(u.truth(marked)))
                && (u.compare(
                    u.send(
                        u.class("Math")?,
                        "abs",
                        &[Number((u.number(u.at(values, i)?)) - (u.number(rolled)))],
                    )?,
                    u.get(this, "EPSILON")?,
                    Comparison::Less,
                ))
            {
                marked = Flag(true);
                u.send(
                    parts,
                    "push",
                    &[u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[u.add(&[u.text("["), text, u.text("]")]), u.text("white")],
                    )?],
                )?;
            } else {
                u.send(
                    parts,
                    "push",
                    &[u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[
                            text,
                            u.send(
                                this,
                                "styleOf",
                                &[
                                    description,
                                    u.at(values, i)?,
                                    Flag(u.equals(
                                        i,
                                        Number((u.number(u.get(values, "length")?)) - (1.0)),
                                    )),
                                ],
                            )?,
                        ],
                    )?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(u.coerce(u.send(parts, "join", &[u.text(" ")])?, Kind::String))
    }

    fn with_range(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let option = Value::arg(args, 0);
        let modifier = Value::arg(args, 1);

        let tip = u.coerce(u.send(this, "rangeTip", &[modifier])?, Kind::String);
        if u.truth(tip) {
            u.set(option, "name", tip)?;
        }
        Ok(option)
    }

    fn explain(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let props = Value::arg(args, 0);

        let mut prop: Value;
        let mut row: Value;
        let mut text: Value;
        let texts = u.list(&[]);
        {
            let iteration_values = props;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                {
                    let iteration_values = u.get(u.class("survarium.data.BonusOrder")?, "lines")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        row = u.at(iteration_values, key_of)?;
                        if u.equals(
                            u.get(row, "prop")?,
                            Number(f64::from(u.int(u.get(prop, "prop_id")?))),
                        ) {
                            text = u.coerce(
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.get(row, "tip")?],
                                )?,
                                Kind::String,
                            );
                            if u.compare(
                                u.send(texts, "indexOf", &[text])?,
                                Number(0.0),
                                Comparison::Less,
                            ) {
                                u.send(texts, "push", &[text])?;
                            }
                            break;
                        }
                    }
                }
            }
        }
        Ok(u.coerce(
            if u.compare(u.get(texts, "length")?, Number(0.0), Comparison::Greater) {
                u.send(texts, "join", &[u.text("; ")])?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn range_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let modifier = Value::arg(args, 0);

        let mut prop: Value;
        let mut rolls: Value;
        let mut description: Value;
        let mut rolled: Value;
        let mut parts: Value;
        let mut marked: Value;
        let mut i: Value;
        let mut text: Value;
        let descriptor = u.send(
            u.class("survarium.data.PropertiesDescriptor")?,
            "getPropertiesDescriptor",
            &[u.text("properties")],
        )?;
        if ((!(u.truth(modifier))) || (!(u.truth(u.get(modifier, "props")?))))
            || (!(u.truth(descriptor)))
        {
            return Ok(u.text(""));
        }
        let mut tip = u.text("");
        {
            let iteration_values = u.get(modifier, "props")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                rolled = Number(u.number(u.send(this, "value", &[prop])?));
                rolls = u.send(
                    this,
                    "rollsOf",
                    &[
                        Number(f64::from(u.int(u.get(prop, "prop_id")?) as u32)),
                        rolled,
                    ],
                )?;
                if !(u.truth(rolls)) {
                    continue;
                }
                description = u.send(
                    descriptor,
                    "getPropertyDescription",
                    &[u.get(prop, "prop_id")?],
                )?;
                if (!(u.truth(description))) || (u.get(description, "prop_name")?.missing()) {
                    continue;
                }
                parts = u.list(&[]);
                marked = Flag(false);
                i = Number(0.0);

                while u.compare(i, u.get(rolls, "length")?, Comparison::Less) {
                    u.iteration()?;
                    text = u.coerce(
                        u.send(this, "format", &[description, u.at(rolls, i)?])?,
                        Kind::String,
                    );
                    if (!(u.truth(marked)))
                        && (u.compare(
                            u.send(
                                u.class("Math")?,
                                "abs",
                                &[Number((u.number(u.at(rolls, i)?)) - (u.number(rolled)))],
                            )?,
                            u.get(this, "EPSILON")?,
                            Comparison::Less,
                        ))
                    {
                        marked = Flag(true);
                        u.send(
                            parts,
                            "push",
                            &[u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[u.add(&[u.text("["), text, u.text("]")]), u.text("white")],
                            )?],
                        )?;
                    } else {
                        u.send(
                            parts,
                            "push",
                            &[u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[text, u.text("gray")],
                            )?],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                tip = u.coerce(
                    u.plus(
                        tip,
                        u.add(&[
                            if u.truth(tip) {
                                u.text("   ")
                            } else {
                                u.text("")
                            },
                            u.get(description, "prop_name")?,
                            u.text(": "),
                            u.send(parts, "join", &[u.text("  ")])?,
                        ]),
                    ),
                    Kind::String,
                );
            }
        }
        Ok(u.coerce(tip, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "EPSILON", Number(0.000001))?;
        u.set(
            this,
            "HOLDING",
            u.list(&[Number(20.0), Number(10.0), Number(117.0), Number(9.0)]),
        )?;
        Ok(Undefined)
    }
}

pub mod pierce_line {
    use super::*;
    pub const PIERCE_LINE: Panel = Panel {
        name: "survarium.item.PierceLine",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ID", Kind::Int),
            Method("of", of),
            Method("kept", kept),
            Method("single", single),
            Method("text", text),
            Method("score", score),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));
        let round = Number(f64::from(u.int(Value::arg(args, 1))));
        let roll = Number(u.number(Value::arg(args, 2)));

        let mut armour: Value;
        if (!u.equals(
            u.at(
                u.get(u.class("survarium.data.BulletPierce")?, "item")?,
                u.string(weapon),
            )?,
            u.text("weapon"),
        )) || (!u.equals(
            u.at(
                u.get(u.class("survarium.data.BulletPierce")?, "item")?,
                u.string(round),
            )?,
            u.text("round"),
        )) {
            return Ok(Null);
        }
        let bullet = Number(u.number(u.send(
            this,
            "single",
            &[Number(
                (u.number(u.send(
                    this,
                    "single",
                    &[Number(u.number(u.at(
                        u.get(u.class("survarium.data.BulletPierce")?, "pierce")?,
                        u.string(weapon),
                    )?))],
                )?)) * (u.number(u.send(
                    this,
                    "single",
                    &[Number(u.number(u.at(
                        u.get(u.class("survarium.data.BulletPierce")?, "pierce")?,
                        u.string(round),
                    )?))],
                )?)),
            )],
        )?));
        let wall = Number(u.number(u.send(
            this,
            "single",
            &[u.plus(
                u.send(
                    this,
                    "single",
                    &[Number(u.number(u.at(
                        u.get(u.class("survarium.data.BulletPierce")?, "wall")?,
                        u.string(weapon),
                    )?))],
                )?,
                u.send(this, "single", &[roll])?,
            )],
        )?));
        let factor = Number(u.number(u.send(
            this,
            "single",
            &[u.plus(
                u.send(this, "single", &[u.plus(Number(1.0), wall)])?,
                u.send(
                    this,
                    "single",
                    &[Number(u.number(u.at(
                        u.get(u.class("survarium.data.BulletPierce")?, "wall")?,
                        u.string(round),
                    )?))],
                )?,
            )],
        )?));
        let mut through = Null;
        let mut rank = Number(0.0);
        while !u
            .at(
                u.get(u.class("survarium.data.WallTiers")?, "key")?,
                u.string(rank),
            )?
            .missing()
        {
            u.iteration()?;
            armour = Number(u.number(u.send(
                this,
                "single",
                &[Number(
                    (u.number(u.send(
                        this,
                        "single",
                        &[Number(u.number(u.at(
                            u.get(u.class("survarium.data.WallTiers")?, "armour")?,
                            u.string(rank),
                        )?))],
                    )?)) / (u.number(factor)),
                )],
            )?));
            if (u.equals(armour, Number(0.0))) || (u.compare(bullet, armour, Comparison::Greater)) {
                through = u.record(&[
                    ("rank", rank),
                    (
                        "key",
                        u.at(
                            u.get(u.class("survarium.data.WallTiers")?, "key")?,
                            u.string(rank),
                        )?,
                    ),
                    ("armour", armour),
                ]);
            }
            rank = Number(f64::from(u.int(Number((u.number(rank)) + 1.0))));
        }
        if through.missing() {
            return Ok(Null);
        }
        Ok(u.record(&[
            ("rank", u.get(through, "rank")?),
            ("key", u.get(through, "key")?),
            (
                "percent",
                u.send(
                    u.class("Math")?,
                    "floor",
                    &[u.plus(
                        Number(
                            (100.0)
                                * (u.number(u.send(
                                    this,
                                    "kept",
                                    &[bullet, u.get(through, "armour")?],
                                )?)),
                        ),
                        Number(0.5),
                    )],
                )?,
            ),
        ]))
    }

    fn kept(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pierce = Number(u.number(Value::arg(args, 0)));
        let armour = Number(u.number(Value::arg(args, 1)));

        if u.equals(armour, Number(0.0)) {
            return Ok(Number(1.0));
        }
        let q = Number(u.number(u.send(
            this,
            "single",
            &[Number((u.number(armour)) / (u.number(pierce)))],
        )?));
        let t = Number(u.number(u.send(
            this,
            "single",
            &[u.plus(
                u.send(this, "single", &[Number((1.0) - (u.number(q)))])?,
                Number(1.0),
            )],
        )?));
        Ok(Number(u.number(u.send(
            this,
            "single",
            &[Number(
                (1.0)
                    - (u.number(u.send(
                        this,
                        "single",
                        &[Number(
                            (u.number(u.send(
                                this,
                                "single",
                                &[Number(
                                    (u.number(u.send(
                                        this,
                                        "single",
                                        &[Number((u.number(t)) * (u.number(q)))],
                                    )?)) * (u.number(q)),
                                )],
                            )?)) * (u.number(q)),
                        )],
                    )?)),
            )],
        )?)))
    }

    fn single(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));

        if u.equals(n, Number(0.0)) {
            return Ok(Number(u.number(n)));
        }
        let sign = Number(u.number(if u.compare(n, Number(0.0), Comparison::Less) {
            Number(-1.0)
        } else {
            Number(1.0)
        }));
        let size = Number((u.number(n)) * (u.number(sign)));
        let mut scale = Number(1.0);

        while u.compare(
            Number((u.number(size)) * (u.number(scale))),
            Number(8388608.0),
            Comparison::Less,
        ) {
            u.iteration()?;
            scale = Number((u.number(scale)) * (2.0));
        }

        while u.compare(
            Number((u.number(size)) * (u.number(scale))),
            Number(16777216.0),
            Comparison::GreaterEqual,
        ) {
            u.iteration()?;
            scale = Number((u.number(scale)) / (2.0));
        }
        let mut whole = Number(u.number(u.send(
            u.class("Math")?,
            "floor",
            &[Number((u.number(size)) * (u.number(scale)))],
        )?));
        let rest = Number(((u.number(size)) * (u.number(scale))) - (u.number(whole)));
        if (u.compare(rest, Number(0.5), Comparison::Greater))
            || ((u.equals(rest, Number(0.5)))
                && (u.equals(Number((u.number(whole)) % (2.0)), Number(1.0))))
        {
            whole = Number((u.number(whole)) + 1.0);
        }
        Ok(Number(
            ((u.number(sign)) * (u.number(whole))) / (u.number(scale)),
        ))
    }

    fn text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let pierce = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_pierce_value"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.get(pierce, "key")?],
                    )?,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[u.text("st_srp_unit_percent"), u.get(pierce, "percent")?],
                    )?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn score(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let pierce = Value::arg(args, 0);
        Ok(Number(u.number(u.plus(
            Number((u.number(u.get(pierce, "rank")?)) * (1000.0)),
            u.get(pierce, "percent")?,
        ))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ID", Number(174.0))?;
        Ok(Undefined)
    }
}

pub mod possible_modifiers {
    use super::*;
    pub const POSSIBLE_MODIFIERS: Panel = Panel {
        name: "survarium.item.PossibleModifiers",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("layer", Kind::Reference),
            Field("GAP", Kind::Number),
            Field("GROUP_GAP", Kind::Number),
            Method("heldOf", held_of),
        ],
        instance: &[
            Field("_skin", Kind::Reference),
            Field("_background", Kind::Reference),
            Field("_body", Kind::Reference),
            Field("_heading", Kind::Reference),
            Field("_rows", Kind::Reference),
            Field("_at", Kind::Reference),
            Write("item", set_item),
            Method("select", select),
            Method("show", show),
            Method("hide", hide),
            Method("dispose", dispose),
            Method("takeSkin", take_skin),
            Method("place", place),
            Method("layOut", lay_out),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut row: Value;

        let mut kind: Value;
        let mut description: Value;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(this, "removeChild", &[row])?;
            }
        }
        u.set(this, "_rows", u.list(&[]))?;
        let descriptor = u.send(
            u.class("survarium.data.PropertiesDescriptor")?,
            "getPropertiesDescriptor",
            &[u.text("properties")],
        )?;
        let icons = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("modifiers")],
        )?;
        let held = u.send(
            u.class("survarium.item.PossibleModifiers")?,
            "heldOf",
            &[value],
        )?;
        {
            let iteration_values = if u.truth(value) {
                u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "kindsOf",
                    &[u.get(value, "dictId")?],
                )?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                kind = u.at(iteration_values, key_of)?;
                description = u.send(
                    descriptor,
                    "getPropertyDescription",
                    &[u.get(kind, "prop_id")?],
                )?;
                row = u.construct(u.class("SrvModifierLabeledRendererSlectable")?, &[])?;
                u.send(this, "addChild", &[row])?;
                u.send(row, "validateNow", &[])?;
                u.set(
                    row,
                    "data",
                    u.record(&[
                        ("icon", u.send(icons, "getIcon", &[u.get(kind, "icon")?])?),
                        (
                            "label",
                            u.add(&[
                                u.get(description, "prop_name")?,
                                u.text(": "),
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "steps",
                                    &[
                                        description,
                                        u.get(kind, "values")?,
                                        if u.at(held, u.get(kind, "prop_id")?)? != Undefined {
                                            u.at(held, u.get(kind, "prop_id")?)?
                                        } else {
                                            Number(f64::NAN)
                                        },
                                    ],
                                )?,
                            ]),
                        ),
                        ("propId", u.get(kind, "prop_id")?),
                        ("group", u.get(kind, "group")?),
                    ]),
                )?;
                u.send(row, "validateNow", &[])?;
                u.send(u.get(this, "_rows")?, "push", &[row])?;
            }
        }
        u.send(this, "place", &[])?;
        Ok(Undefined)
    }

    fn held_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut modifier: Value;
        let mut prop: Value;
        let held = u.record(&[]);
        {
            let iteration_values = if (u.truth(item)) && (u.truth(u.get(item, "modifiers")?)) {
                u.get(item, "modifiers")?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(modifier, "isDefault")?)) || (u.truth(u.get(modifier, "state")?))
                {
                    continue;
                }
                {
                    let iteration_values = u.get(modifier, "props")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        prop = u.at(iteration_values, key_of)?;
                        u.put(
                            held,
                            u.get(prop, "prop_id")?,
                            u.send(
                                u.class("survarium.item.ModificationRolls")?,
                                "value",
                                &[prop],
                            )?,
                        )?;
                    }
                }
            }
        }
        Ok(held)
    }

    fn select(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Value::arg(args, 0);
        let mut row: Value;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.set(row, "selected", {
                    let test = Flag(prop_id != Undefined);
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.path(row, &["data", "propId"])?, prop_id))
                    }
                })?;
            }
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let window = Value::arg(args, 0);
        let top = Number(u.number(Value::arg(args, 1)));
        u.set(this, "_at", u.record(&[("window", window), ("top", top)]))?;
        u.send(this, "place", &[])?;
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_at", Null)?;
        u.send(this, "place", &[])?;
        Ok(Undefined)
    }

    fn dispose(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "takeSkin")?,
            ],
        )?;
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        Ok(Undefined)
    }

    fn take_skin(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (((u.path(this, &["_skin", "background"])?.missing())
            || (u.path(this, &["_skin", "topBlackContainer"])?.missing()))
            || (u.path(this, &["_skin", "criticalSeparator"])?.missing()))
            || (u
                .path(this, &["_skin", "criticalSeparator", "textField"])?
                .missing())
        {
            return Ok(Undefined);
        }
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "takeSkin")?,
            ],
        )?;
        u.set(this, "_background", u.path(this, &["_skin", "background"])?)?;
        u.set(
            this,
            "_body",
            u.path(this, &["_skin", "topBlackContainer"])?,
        )?;
        u.set(
            this,
            "_heading",
            u.path(this, &["_skin", "criticalSeparator"])?,
        )?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "_background")?, Number(0.0)],
        )?;
        u.send(this, "addChildAt", &[u.get(this, "_body")?, Number(1.0)])?;
        u.send(this, "addChildAt", &[u.get(this, "_heading")?, Number(2.0)])?;
        u.send(this, "removeChild", &[u.get(this, "_skin")?])?;
        u.set(this, "_skin", Null)?;
        u.set(u.get(this, "_heading")?, "visible", Flag(true))?;
        u.set(
            u.path(this, &["_heading", "textField"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_possible_modifiers")],
            )?,
        )?;
        u.set(this, "alpha", Number(1.0))?;
        u.send(this, "place", &[])?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_skin")?.missing() {
            return Ok(Undefined);
        }
        u.set(this, "visible", {
            let test = Flag(!u.get(this, "_at")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.path(this, &["_rows", "length"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        })?;
        if !(u.truth(u.get(this, "visible")?)) {
            return Ok(Undefined);
        }
        u.send(this, "layOut", &[])?;
        let bounds = u.send(
            u.path(this, &["_at", "window"])?,
            "getBounds",
            &[u.get(u.class("survarium.item.PossibleModifiers")?, "layer")?],
        )?;
        let right = Number(u.number(u.get(
            u.send(
                u.get(u.class("survarium.item.PossibleModifiers")?, "layer")?,
                "globalToLocal",
                &[u.construct(
                    u.class("Point")?,
                    &[
                        u.path(
                            u.class("survarium.item.PossibleModifiers")?,
                            &["layer", "stage", "stageWidth"],
                        )?,
                        Number(0.0),
                    ],
                )?],
            )?,
            "x",
        )?));
        let w = Number(u.number(u.path(this, &["_background", "width"])?));
        u.set(
            this,
            "x",
            if u.compare(
                u.add(&[u.get(bounds, "right")?, Number(3.0), w]),
                right,
                Comparison::LessEqual,
            ) {
                u.plus(u.get(bounds, "right")?, Number(3.0))
            } else {
                Number(((u.number(u.get(bounds, "left")?)) - (3.0)) - (u.number(w)))
            },
        )?;
        let anchor = u.send(
            u.path(this, &["_at", "window", "parent"])?,
            "localToGlobal",
            &[u.construct(
                u.class("Point")?,
                &[Number(0.0), u.path(this, &["_at", "top"])?],
            )?],
        )?;
        u.set(
            this,
            "y",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.get(bounds, "top")?,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(
                                u.send(
                                    u.get(u.class("survarium.item.PossibleModifiers")?, "layer")?,
                                    "globalToLocal",
                                    &[anchor],
                                )?,
                                "y",
                            )?,
                            Number(
                                (u.number(u.get(bounds, "bottom")?))
                                    - (u.number(u.path(this, &["_background", "height"])?)),
                            ),
                        ],
                    )?,
                ],
            )?,
        )?;
        u.send(
            u.get(u.class("survarium.item.PossibleModifiers")?, "layer")?,
            "addChild",
            &[this],
        )?;
        Ok(Undefined)
    }

    fn lay_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;

        let mut w = Number(u.number(u.plus(u.path(this, &["_heading", "width"])?, Number(12.0))));
        u.set(
            u.get(this, "_heading")?,
            "y",
            Number(
                (u.number(u.plus(
                    Number(2.0),
                    u.get(u.class("survarium.item.PossibleModifiers")?, "GAP")?,
                ))) - (u.number(u.path(this, &["_heading", "textField", "y"])?)),
            ),
        )?;
        let mut y = Number(u.number(u.add(&[
            Number(2.0),
            u.get(u.class("survarium.item.PossibleModifiers")?, "GAP")?,
            u.path(this, &["_heading", "textField", "textHeight"])?,
            Number(4.0),
            u.get(u.class("survarium.item.PossibleModifiers")?, "GAP")?,
        ])));
        let mut group = Undefined;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (group != Undefined) && (!u.equals(u.path(row, &["data", "group"])?, group)) {
                    y = Number(u.number(u.plus(
                        y,
                        u.get(u.class("survarium.item.PossibleModifiers")?, "GROUP_GAP")?,
                    )));
                }
                group = u.path(row, &["data", "group"])?;
                u.set(row, "x", Number(8.0))?;
                u.set(row, "y", y)?;
                y = Number(u.number(u.plus(y, u.get(u.send(row, "getRect", &[row])?, "height")?)));
                w = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        w,
                        u.add(&[
                            u.get(row, "x")?,
                            u.path(row, &["textFieldLabel", "x"])?,
                            u.path(row, &["textFieldLabel", "textWidth"])?,
                            Number(12.0),
                        ]),
                    ],
                )?));
            }
        }
        u.set(
            u.get(this, "_background")?,
            "x",
            u.set(u.get(this, "_background")?, "y", Number(0.0))?,
        )?;
        u.set(
            u.get(this, "_background")?,
            "width",
            u.send(u.class("Math")?, "ceil", &[w])?,
        )?;
        u.set(
            u.get(this, "_background")?,
            "height",
            u.send(u.class("Math")?, "ceil", &[u.plus(y, Number(6.0))])?,
        )?;
        u.set(
            u.get(this, "_body")?,
            "x",
            u.set(u.get(this, "_body")?, "y", Number(2.0))?,
        )?;
        u.set(
            u.get(this, "_body")?,
            "width",
            Number((u.number(u.path(this, &["_background", "width"])?)) - (4.0)),
        )?;
        u.set(
            u.get(this, "_body")?,
            "height",
            Number((u.number(u.path(this, &["_background", "height"])?)) - (4.0)),
        )?;
        u.set(
            u.get(this, "_heading")?,
            "x",
            Number(
                ((u.number(u.path(this, &["_background", "width"])?))
                    - (u.number(u.path(this, &["_heading", "width"])?)))
                    / (2.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAP", Number(3.0))?;
        u.set(this, "GROUP_GAP", Number(8.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_rows", u.list(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "alpha", Number(0.0))?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        u.set(
            this,
            "_skin",
            u.send(
                u.class("survarium.controls.ItemInfoRenderer")?,
                "warningSkin",
                &[],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_skin")?])?;
        u.send(
            u.get(u.class("survarium.item.PossibleModifiers")?, "layer")?,
            "addChild",
            &[this],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "takeSkin")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod reroll_preview {
    use super::*;
    pub const REROLL_PREVIEW: Panel = Panel {
        name: "survarium.item.RerollPreview",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("START", Kind::Int),
            Field("items", Kind::Reference),
            Field("replyItem", Kind::Uint),
            Method("clear", clear),
            Method("take", take),
            Method("copy", copy),
            Method("state", state),
            Method("waiting", waiting),
            Method("sent", sent),
            Method("confirmed", confirmed),
            Method("defer", defer),
            Method("next", next),
            Method("upgrade", upgrade),
            Method("reroll", reroll),
            Method("draw", draw),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "items", u.record(&[]))?;
        u.set(this, "replyItem", Number(0.0))?;
        Ok(Undefined)
    }

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        let mut row: Value;
        let mut line: Value;
        let mut id: Value;
        let mut state: Value;
        if ((!(u.truth(rows))) || (!(u.truth(u.get(rows, "length")?))))
            || (!u.equals(
                Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?)),
                u.get(this, "START")?,
            ))
        {
            return Ok(Flag(false));
        }
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                line = u.coerce(u.string(u.get(row, "nickname")?), Kind::String);
                if (!u.equals(
                    Number(u.number(u.get(row, "place")?)),
                    u.get(this, "START")?,
                )) || (!(u.truth(u.send(
                    u.pattern("^[SW]2[0-9a-f]{24}[01]$", "")?,
                    "test",
                    &[line],
                )?))) {
                    continue;
                }
                id = Number(f64::from(u.int(u.builtin(
                    Builtin::ParseInt,
                    &[
                        u.send(line, "substr", &[Number(2.0), Number(8.0)])?,
                        Number(16.0),
                    ],
                )?) as u32));
                if u.equals(u.send(line, "charAt", &[Number(0.0)])?, u.text("W")) {
                    u.set(this, "replyItem", id)?;
                }
                state = u.at(u.get(this, "items")?, id)?;
                if !(u.truth(state)) {
                    u.put(u.get(this, "items")?, id, {
                        state = u.record(&[("pending", Number(0.0))]);
                        state
                    })?;
                }
                u.set(
                    state,
                    "server",
                    u.record(&[
                        (
                            "seed",
                            Number(f64::from(u.int(u.builtin(
                                Builtin::ParseInt,
                                &[
                                    u.send(line, "substr", &[Number(10.0), Number(8.0)])?,
                                    Number(16.0),
                                ],
                            )?) as u32)),
                        ),
                        (
                            "cost",
                            Number(f64::from(u.int(u.builtin(
                                Builtin::ParseInt,
                                &[
                                    u.send(line, "substr", &[Number(18.0), Number(8.0)])?,
                                    Number(16.0),
                                ],
                            )?) as u32)),
                        ),
                        (
                            "paid",
                            Flag(u.equals(u.send(line, "charAt", &[Number(26.0)])?, u.text("1"))),
                        ),
                    ]),
                )?;
                if !(u.truth(u.get(state, "pending")?)) {
                    u.set(
                        state,
                        "local",
                        u.send(this, "copy", &[u.get(state, "server")?])?,
                    )?;
                }
            }
        }
        Ok(Flag(true))
    }

    fn copy(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        Ok(u.record(&[
            ("seed", u.get(s, "seed")?),
            ("cost", u.get(s, "cost")?),
            ("paid", u.get(s, "paid")?),
        ]))
    }

    fn state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(if u.truth(u.at(u.get(this, "items")?, item)?) {
            u.get(u.at(u.get(this, "items")?, item)?, "local")?
        } else {
            Null
        })
    }

    fn waiting(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth({
            let test = u.at(u.get(this, "items")?, item)?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.get(u.at(u.get(this, "items")?, item)?, "pending")?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        })))
    }

    fn sent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let cost = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let donor = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let modifier = args.get(3).copied().unwrap_or(Null);
        {
            let target_obj = u.at(u.get(this, "items")?, item)?;
            u.set(
                target_obj,
                "pending",
                Number((u.number(u.get(target_obj, "pending")?)) + 1.0),
            )?
        };
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "rerollSent",
            &[cost, item, donor, modifier],
        )?;
        Ok(Undefined)
    }

    fn confirmed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let s = u.at(u.get(this, "items")?, item)?;
        if ((!(u.truth(s))) || (!(u.truth(u.get(s, "pending")?))))
            || (u.truth({
                let target_obj = s;
                u.set(
                    target_obj,
                    "pending",
                    Number((u.number(u.get(target_obj, "pending")?)) - 1.0),
                )?
            }))
        {
            return Ok(Undefined);
        }
        u.set(s, "local", u.send(this, "copy", &[u.get(s, "server")?])?)?;
        let redraw = u.get(s, "redraw")?;
        u.set(s, "redraw", Null)?;
        if !redraw.missing() {
            u.call(redraw, &[])?;
        }
        Ok(Undefined)
    }

    fn defer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let redraw = Value::arg(args, 1);
        if !(u.truth(u.send(this, "waiting", &[item])?)) {
            return Ok(Flag(false));
        }
        u.set(u.at(u.get(this, "items")?, item)?, "redraw", redraw)?;
        Ok(Flag(true))
    }

    fn next(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let seed = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.plus(Number((u.number(seed)) * (1664525.0)), Number(1013904223.0))) as u32,
        ))) as u32)))
    }

    fn upgrade(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.send(this, "draw", &[item, Number(0.0), Number(1.0)])
    }

    fn reroll(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let replaced = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if !(u.truth(replaced)) {
            return Ok(Null);
        }
        u.send(this, "draw", &[item, replaced, Number(3.0)])
    }

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let replaced = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let count = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let mut kind: Value;

        let mut mod_: Value;
        let mut row = Null;

        let mut fresh: Value;
        let mut from: Value;
        let mut total: Value;
        let mut ticket: Value;
        let s = u.send(this, "state", &[u.get(item, "itemId")?])?;
        if (!(u.truth(s))) || (u.truth(u.get(s, "paid")?)) {
            return Ok(Null);
        }
        let mask = u.coerce(
            u.at(
                u.get(u.class("survarium.data.ItemRolls")?, "kinds")?,
                u.string(u.get(item, "dictId")?),
            )?,
            Kind::String,
        );
        if !(u.truth(mask)) {
            return Ok(Null);
        }
        let allowed = u.record(&[]);
        {
            let iteration_values = u.send(mask, "split", &[u.text(" ")])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                kind = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.put(allowed, kind, Flag(true))?;
            }
        }
        let held = u.record(&[]);
        {
            let iteration_values = u.get(item, "modifiers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                mod_ = u.at(iteration_values, key_of)?;
                if ((!(u.truth(u.get(mod_, "isDefault")?))) && (!(u.truth(u.get(mod_, "state")?))))
                    && (!u.equals(u.get(mod_, "id")?, replaced))
                {
                    u.put(held, u.get(mod_, "id")?, Flag(true))?;
                }
            }
        }
        {
            let iteration_values = u.get(u.class("survarium.data.RollRows")?, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.truth(u.at(held, u.get(row, "id")?)?) {
                    u.remove(allowed, u.get(row, "kind")?)?;
                }
            }
        }
        let pool = u.list(&[]);
        {
            let iteration_values = u.get(u.class("survarium.data.RollRows")?, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if ((u.truth(u.at(allowed, u.get(row, "kind")?)?))
                    && (u.compare(u.get(row, "weight")?, Number(0.0), Comparison::Greater)))
                    && (!u.equals(u.get(row, "id")?, replaced))
                {
                    u.send(pool, "push", &[row])?;
                }
            }
        }
        let result = u.list(&[]);
        let kinds = u.record(&[]);
        let mut seed = Number(f64::from(u.int(Number(f64::from(
            u.int(u.get(s, "seed")?) ^ -1525552717_i32,
        ))) as u32));

        while (u.truth(u.get(pool, "length")?))
            && (u.compare(u.get(result, "length")?, count, Comparison::Less))
        {
            u.iteration()?;
            fresh = u.list(&[]);
            {
                let iteration_values = pool;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    if !(u.truth(u.at(kinds, u.get(row, "kind")?)?)) {
                        u.send(fresh, "push", &[row])?;
                    }
                }
            }
            from = if u.truth(u.get(fresh, "length")?) {
                fresh
            } else {
                pool
            };
            total = Number(0.0);
            {
                let iteration_values = from;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    total = Number(f64::from(u.int(u.plus(total, u.get(row, "weight")?)) as u32));
                }
            }
            seed = Number(f64::from(u.int(u.send(this, "next", &[seed])?) as u32));
            ticket = Number(f64::from(
                u.int(Number((u.number(seed)) % (u.number(total)))) as u32,
            ));
            {
                let iteration_values = from;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    if u.compare(ticket, u.get(row, "weight")?, Comparison::Less) {
                        break;
                    }
                    ticket = Number(f64::from(u.int(Number(
                        (u.number(ticket)) - (u.number(u.get(row, "weight")?)),
                    )) as u32));
                }
            }
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("id", u.get(row, "id")?),
                    ("icon", u.get(row, "icon")?),
                    ("state", Number(0.0)),
                    (
                        "props",
                        u.list(&[u.record(&[
                            ("prop_id", u.get(row, "prop")?),
                            ("prop_value", Number(u.number(u.get(row, "value")?))),
                        ])]),
                    ),
                ])],
            )?;
            u.put(kinds, u.get(row, "kind")?, Flag(true))?;
            u.send(
                pool,
                "splice",
                &[u.send(pool, "indexOf", &[row])?, Number(1.0)],
            )?;
        }
        if !(u.truth(u.get(result, "length")?)) {
            return Ok(Null);
        }
        u.set(s, "seed", u.send(this, "next", &[u.get(s, "seed")?])?)?;
        u.set(s, "paid", Flag(!u.equals(replaced, Number(0.0))))?;
        Ok(result)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "START", Number(2097500001.0))?;
        u.set(this, "items", u.record(&[]))?;
        Ok(Undefined)
    }
}

pub mod weapon_detail_caption {
    use super::*;
    pub const WEAPON_DETAIL_CAPTION: Panel = Panel {
        name: "survarium.item.WeaponDetailCaption",
        base: "Sprite",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("kind", Kind::String),
            Field("contentHeight", Kind::Number),
        ],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let entry = Value::arg(args, 0);

        u.base_init(this, "Sprite", &[])?;
        u.set(this, "kind", u.get(entry, "kind")?)?;
        let skin = u.construct(u.class("temp_test_fla.weapon_compare_mc_8")?, &[])?;
        u.send(u.get(skin, "indicator")?, "validateNow", &[])?;
        u.set(
            this,
            "textField",
            u.path(skin, &["indicator", "textFieldLabel"])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "textField")?])?;
        u.set(this, "scaleX", u.path(skin, &["indicator", "scaleX"])?)?;
        u.set(this, "scaleY", u.path(skin, &["indicator", "scaleY"])?)?;
        u.set(this, "x", u.path(skin, &["indicator", "x"])?)?;
        u.set(this, "y", u.path(skin, &["indicator", "y"])?)?;
        let format = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
        u.set(
            format,
            "size",
            if u.equals(u.get(this, "kind")?, u.text("heading")) {
                Number(16.0)
            } else {
                Number(14.0)
            },
        )?;
        u.set(
            format,
            "color",
            if u.equals(u.get(this, "kind")?, u.text("heading")) {
                Number(14147292.0)
            } else {
                if u.equals(u.get(this, "kind")?, u.text("hint")) {
                    Number(8095105.0)
                } else {
                    Number(12373195.0)
                }
            },
        )?;
        u.set(u.get(this, "textField")?, "defaultTextFormat", format)?;
        u.set(
            u.get(this, "textField")?,
            "multiline",
            u.set(u.get(this, "textField")?, "wordWrap", Flag(true))?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "width",
            Number(
                (u.number(u.plus(
                    u.path(skin, &["indicator", "textFieldValue", "x"])?,
                    u.path(skin, &["indicator", "textFieldValue", "width"])?,
                ))) - (u.number(u.path(this, &["textField", "x"])?)),
            ),
        )?;
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "textField")?, "text", u.get(entry, "text")?)?;
        u.send(u.get(this, "textField")?, "setTextFormat", &[format])?;
        u.set(u.get(this, "textField")?, "selectable", Flag(false))?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        u.set(
            this,
            "contentHeight",
            u.plus(
                u.path(this, &["textField", "textHeight"])?,
                if u.equals(u.get(this, "kind")?, u.text("heading")) {
                    Number(12.0)
                } else {
                    Number(7.0)
                },
            ),
        )?;
        if u.equals(u.get(this, "kind")?, u.text("heading")) {
            u.send(u.get(this, "graphics")?, "beginFill", &[Number(526857.0)])?;
            u.send(
                u.get(this, "graphics")?,
                "drawRect",
                &[
                    Number((u.number(u.path(this, &["textField", "x"])?)) - (3.0)),
                    Number((u.number(u.path(this, &["textField", "y"])?)) - (3.0)),
                    u.plus(u.path(this, &["textField", "width"])?, Number(6.0)),
                    u.get(this, "contentHeight")?,
                ],
            )?;
            u.send(u.get(this, "graphics")?, "endFill", &[])?;
            u.send(
                u.get(this, "graphics")?,
                "lineStyle",
                &[Number(1.0), Number(2962481.0)],
            )?;
            u.send(
                u.get(this, "graphics")?,
                "moveTo",
                &[
                    Number((u.number(u.path(this, &["textField", "x"])?)) - (3.0)),
                    Number((u.number(u.path(this, &["textField", "y"])?)) - (3.0)),
                ],
            )?;
            u.send(
                u.get(this, "graphics")?,
                "lineTo",
                &[
                    u.add(&[
                        u.path(this, &["textField", "x"])?,
                        u.path(this, &["textField", "width"])?,
                        Number(3.0),
                    ]),
                    Number((u.number(u.path(this, &["textField", "y"])?)) - (3.0)),
                ],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod weapon_details {
    use super::*;
    pub const WEAPON_DETAILS: Panel = Panel {
        name: "survarium.item.WeaponDetails",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FIRST", Kind::Int),
            Field("LAST", Kind::Int),
            Field("CHAMBER", Kind::Int),
            Field("TACTICAL", Kind::Int),
            Field("DAMAGE", Kind::Int),
            Field("ARP", Kind::Int),
            Field("ROUND_DAMAGE", Kind::Int),
            Field("ROUND_ARP", Kind::Int),
            Field("SPEED", Kind::Int),
            Field("PELLETS", Kind::Int),
            Field("WALL", Kind::Int),
            Field("SHOT", Kind::String),
            Method("read", read),
            Method("line", line),
            Method("roundsOf", rounds_of),
            Method("roundOf", round_of),
            Method("bestRoundFactor", best_round_factor),
            Method("roundFactor", round_factor),
            Method("copy", copy),
            Method("fromProperties", from_properties),
            Method("sumsOf", sums_of),
            Method("decimals", decimals),
            Method("number", number),
            Method("bestOf", best_of),
            Method("scoreOf", score_of),
            Method("statRow", stat_row),
            Method("sameKind", same_kind),
            Method("kindsOf", kinds_of),
            Method("recoilNumber", recoil_number),
        ],
        instance: &[
            Field("values", Kind::Reference),
            Field("base", Kind::Reference),
            Field("rounds", Kind::Reference),
            Field("ownRounds", Kind::Reference),
            Field("damage", Kind::Number),
            Field("arp", Kind::Number),
            Field("heard", Kind::Number),
            Field("ownHeard", Kind::Number),
            Method("applyWeaponModifiers", apply_weapon_modifiers),
            Method("has", has),
            Method("shown", shown),
            Method("verdictOf", verdict_of),
            Method("scalar", scalar),
            Method("chamber", chamber),
            Method("roundStats", round_stats),
            Method("roundStat", round_stat),
            Method("kinds", kinds),
            Method("shot", shot),
            Method("tactical", tactical),
            Method("kickRange", kick_range),
            Method("variability", variability),
            Method("both", both),
            Method("recoil", recoil),
            Method("rows", rows),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn read(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let effects = args.get(1).copied().unwrap_or(Null);

        let mut id: Value;
        if (item.missing()) || (!(u.truth(u.get(item, "isWeapon")?))) {
            return Ok(Null);
        }
        let details = u.send(this, "fromProperties", &[u.get(item, "properties")?])?;
        if details.missing() {
            return Ok(Null);
        }
        let modifiers = if effects.missing() {
            u.get(item, "modifiers")?
        } else {
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "withFitted",
                &[item],
            )?
        };
        let wall = Number(u.number(u.at(
            u.send(
                this,
                "sumsOf",
                &[modifiers, u.list(&[u.get(this, "WALL")?])],
            )?,
            u.get(this, "WALL")?,
        )?));
        u.set(
            details,
            "rounds",
            u.send(this, "roundsOf", &[u.get(item, "dictId")?, wall])?,
        )?;
        let loaded = if effects.missing() {
            Null
        } else {
            u.send(effects, "roundOf", &[u.get(item, "dictId")?])?
        };
        if !loaded.missing() {
            u.set(details, "ownRounds", u.get(details, "rounds")?)?;
            u.set(
                details,
                "rounds",
                u.list(&[u.send(
                    this,
                    "roundOf",
                    &[
                        u.get(loaded, "properties")?,
                        u.get(item, "dictId")?,
                        u.get(loaded, "id")?,
                        wall,
                    ],
                )?]),
            )?;
        }
        u.set(
            details,
            "heard",
            u.set(
                details,
                "ownHeard",
                Number(u.number(u.at(
                    u.get(u.class("survarium.data.ShotReach")?, "clear")?,
                    u.string(u.get(item, "dictId")?),
                )?)),
            )?,
        )?;
        let bare = u.coerce(
            u.at(
                u.get(u.class("survarium.data.ShotReach")?, "muzzle")?,
                u.string(u.get(item, "dictId")?),
            )?,
            Kind::String,
        );
        if ((!effects.missing()) && (u.truth(bare)))
            && (u.truth(u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "attachedIn",
                &[item, Number(4.0)],
            )?))
        {
            u.set(details, "heard", Number(u.number(bare)))?;
        }
        u.set(
            details,
            "damage",
            u.send(
                this,
                "line",
                &[u.get(item, "properties")?, u.get(this, "DAMAGE")?],
            )?,
        )?;
        u.set(
            details,
            "arp",
            u.send(
                this,
                "line",
                &[u.get(item, "properties")?, u.get(this, "ARP")?],
            )?,
        )?;
        if !effects.missing() {
            u.set(
                details,
                "base",
                u.send(this, "copy", &[u.get(details, "values")?])?,
            )?;
        }
        u.send(details, "applyWeaponModifiers", &[modifiers])?;
        if !effects.missing() {
            {
                let iteration_values = u.get(details, "values")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    id = u.coerce(key_of, Kind::String);
                    u.put(
                        u.get(details, "values")?,
                        id,
                        u.send(
                            effects,
                            "stat",
                            &[
                                item,
                                Number(f64::from(u.int(id))),
                                u.at(u.get(details, "values")?, id)?,
                            ],
                        )?,
                    )?;
                }
            }
        }
        Ok(details)
    }

    fn line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let properties = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut prop: Value;
        let mut n: Value;
        {
            let iteration_values = properties;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if !u.equals(u.get(prop, "prop_id")?, id) {
                    continue;
                }
                n = Number(u.number(u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "value",
                    &[prop],
                )?));
                if u.truth(u.builtin(Builtin::IsFinite, &[n])?) {
                    return Ok(Number(u.number(n)));
                }
            }
        }
        Ok(Number(f64::NAN))
    }

    fn rounds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));
        let wall = Number(u.number(Value::arg(args, 1)));

        let mut id: Value;
        let mut round: Value;
        let items = u.send(
            u.class("survarium.data.ItemDescriptor")?,
            "getItemDescriptor",
            &[u.text("InventoryItems")],
        )?;
        let out = u.list(&[]);
        {
            let iteration_values =
                u.send(u.class("survarium.item.ItemFactory")?, "getList", &[weapon])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                round = u.send(
                    this,
                    "roundOf",
                    &[
                        u.get(
                            u.send(items, "getItemDescription", &[id])?,
                            "item_properties",
                        )?,
                        weapon,
                        id,
                        wall,
                    ],
                )?;
                if (((!(u.truth(u.builtin(Builtin::IsNan, &[u.get(round, "damage")?])?)))
                    || (!(u.truth(u.builtin(Builtin::IsNan, &[u.get(round, "arp")?])?))))
                    || (!(u.truth(u.builtin(Builtin::IsNan, &[u.get(round, "speed")?])?))))
                    || (!u.get(round, "pierce")?.missing())
                {
                    u.send(out, "push", &[round])?;
                }
            }
        }
        Ok(out)
    }

    fn round_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let props = Value::arg(args, 0);
        let weapon = Number(f64::from(u.int(Value::arg(args, 1))));
        let id = Number(f64::from(u.int(Value::arg(args, 2))));
        let wall = Number(u.number(Value::arg(args, 3)));
        Ok(u.record(&[
            (
                "damage",
                Number(
                    (u.number(u.send(this, "line", &[props, u.get(this, "ROUND_DAMAGE")?])?))
                        / (100.0),
                ),
            ),
            (
                "arp",
                Number(
                    (u.number(u.send(this, "line", &[props, u.get(this, "ROUND_ARP")?])?))
                        / (100.0),
                ),
            ),
            (
                "speed",
                u.send(this, "line", &[props, u.get(this, "SPEED")?])?,
            ),
            (
                "pellets",
                u.send(this, "line", &[props, u.get(this, "PELLETS")?])?,
            ),
            (
                "pierce",
                u.send(
                    u.class("survarium.item.PierceLine")?,
                    "of",
                    &[weapon, id, wall],
                )?,
            ),
        ]))
    }

    fn best_round_factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut round: Value;
        let mut k: Value;
        if ((item.missing()) || (!(u.truth(u.get(item, "isWeapon")?))))
            || ((!u.equals(id, u.get(this, "DAMAGE")?)) && (!u.equals(id, u.get(this, "ARP")?)))
        {
            return Ok(Number(1.0));
        }
        let mut rounds = u.send(
            this,
            "roundsOf",
            &[
                u.get(item, "dictId")?,
                u.at(
                    u.send(
                        this,
                        "sumsOf",
                        &[u.get(item, "modifiers")?, u.list(&[u.get(this, "WALL")?])],
                    )?,
                    u.get(this, "WALL")?,
                )?,
            ],
        )?;
        let kinds = u.send(this, "kindsOf", &[rounds])?;
        if !kinds.missing() {
            rounds = u.get(kinds, "slug")?;
        }
        let mut best = Number(f64::NAN);
        {
            let iteration_values = rounds;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                round = u.at(iteration_values, key_of)?;
                k = Number(u.number(if u.equals(id, u.get(this, "DAMAGE")?) {
                    u.get(round, "damage")?
                } else {
                    u.get(round, "arp")?
                }));
                if (!(u.truth(u.builtin(Builtin::IsNan, &[k])?)))
                    && ((u.truth(u.builtin(Builtin::IsNan, &[best])?))
                        || (u.compare(k, best, Comparison::Greater)))
                {
                    best = Number(u.number(k));
                }
            }
        }
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[best])?) {
                Number(1.0)
            } else {
                best
            },
        )))
    }

    fn round_factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let effects = Value::arg(args, 2);

        let loaded = if (((effects.missing()) || (item.missing()))
            || (!(u.truth(u.get(item, "isWeapon")?))))
            || ((!u.equals(id, u.get(this, "DAMAGE")?)) && (!u.equals(id, u.get(this, "ARP")?)))
        {
            Null
        } else {
            u.send(effects, "roundOf", &[u.get(item, "dictId")?])?
        };
        if loaded.missing() {
            return Ok(Number(u.number(u.send(
                this,
                "bestRoundFactor",
                &[item, id],
            )?)));
        }
        let k = Number(
            (u.number(u.send(
                this,
                "line",
                &[
                    u.get(loaded, "properties")?,
                    if u.equals(id, u.get(this, "DAMAGE")?) {
                        u.get(this, "ROUND_DAMAGE")?
                    } else {
                        u.get(this, "ROUND_ARP")?
                    },
                ],
            )?)) / (100.0),
        );
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[k])?) {
                Number(1.0)
            } else {
                k
            },
        )))
    }

    fn copy(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let from = Value::arg(args, 0);

        let mut id: Value;
        let to = u.record(&[]);
        {
            let iteration_values = from;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                u.put(to, id, u.at(from, id)?)?;
            }
        }
        Ok(to)
    }

    fn from_properties(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let properties = Value::arg(args, 0);

        let mut prop: Value;
        let mut n: Value;
        let ratio: Value;
        let data = u.record(&[]);
        {
            let iteration_values = properties;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if ((u.compare(
                    u.get(prop, "prop_id")?,
                    u.get(this, "FIRST")?,
                    Comparison::Less,
                )) || (u.compare(
                    u.get(prop, "prop_id")?,
                    u.get(this, "LAST")?,
                    Comparison::Greater,
                ))) && (!u.equals(u.get(prop, "prop_id")?, u.get(this, "TACTICAL")?))
                {
                    continue;
                }
                n = Number(u.number(u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "value",
                    &[prop],
                )?));
                if (u.truth(u.builtin(Builtin::IsFinite, &[n])?))
                    && (u.compare(n, Number(0.0), Comparison::GreaterEqual))
                {
                    u.put(data, u.get(prop, "prop_id")?, n)?;
                }
            }
        }
        if (((u.at(data, Number(138.0))?.missing()) || (u.at(data, Number(139.0))?.missing()))
            || (u.at(data, Number(140.0))?.missing()))
            || (u.at(data, Number(141.0))?.missing())
        {
            return Ok(Null);
        }
        if u.at(data, Number(152.0))?.missing() {
            u.put(data, Number(152.0), Number(1.0))?;
        }
        if (u.at(data, u.get(this, "TACTICAL")?)? != Undefined)
            && (u.compare(
                u.at(data, u.get(this, "TACTICAL")?)?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            ratio = Number(u.number(u.at(data, u.get(this, "TACTICAL")?)?));
            u.put(data, u.get(this, "TACTICAL")?, u.at(data, Number(138.0))?)?;
            {
                let target_obj = data;
                let key_at = Number(138.0);
                u.put(
                    target_obj,
                    key_at,
                    Number((u.number(u.at(target_obj, key_at)?)) * (u.number(ratio))),
                )?
            };
        } else {
            u.remove(data, u.get(this, "TACTICAL")?)?;
        }
        u.construct(u.class("survarium.item.WeaponDetails")?, &[data])
    }

    fn sums_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let modifiers = Value::arg(args, 0);
        let ids = Value::arg(args, 1);

        let mut id: Value;
        let mut modifier: Value;
        let mut prop: Value;
        let mut amount: Value;
        let sums = u.record(&[]);
        {
            let iteration_values = ids;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                u.put(sums, id, Number(0.0))?;
            }
        }
        {
            let iteration_values = modifiers;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier = u.at(iteration_values, key_of)?;
                if (modifier.missing()) || (!(u.is(u.get(modifier, "props")?, u.class("Array")?))) {
                    continue;
                }
                {
                    let iteration_values = u.get(modifier, "props")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        prop = u.at(iteration_values, key_of)?;
                        if u.at(sums, u.get(prop, "prop_id")?)? == Undefined {
                            continue;
                        }
                        amount = Number(u.number(u.send(
                            u.class("survarium.item.ModificationRolls")?,
                            "value",
                            &[prop],
                        )?));
                        if u.truth(u.builtin(Builtin::IsFinite, &[amount])?) {
                            {
                                let target_obj = sums;
                                let key_at = u.get(prop, "prop_id")?;
                                u.put(
                                    target_obj,
                                    key_at,
                                    u.plus(u.at(target_obj, key_at)?, amount),
                                )?
                            };
                        }
                    }
                }
            }
        }
        Ok(sums)
    }

    fn apply_weapon_modifiers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let modifiers = Value::arg(args, 0);

        let sums = u.send(
            u.class("survarium.item.WeaponDetails")?,
            "sumsOf",
            &[
                modifiers,
                u.list(&[Number(24.0), Number(114.0), Number(115.0), Number(119.0)]),
            ],
        )?;
        {
            let target_obj = u.get(this, "values")?;
            let key_at = Number(139.0);
            u.put(
                target_obj,
                key_at,
                Number(
                    (u.number(u.at(target_obj, key_at)?))
                        * (u.number(u.send(
                            u.class("Math")?,
                            "max",
                            &[Number(0.0), u.plus(Number(1.0), u.at(sums, Number(24.0))?)],
                        )?)),
                ),
            )?
        };
        {
            let target_obj = u.get(this, "values")?;
            let key_at = Number(140.0);
            u.put(
                target_obj,
                key_at,
                Number(
                    (u.number(u.at(target_obj, key_at)?))
                        * (u.number(u.send(
                            u.class("Math")?,
                            "max",
                            &[Number(0.0), u.plus(Number(1.0), u.at(sums, Number(24.0))?)],
                        )?)),
                ),
            )?
        };
        {
            let target_obj = u.get(this, "values")?;
            let key_at = Number(138.0);
            u.put(
                target_obj,
                key_at,
                Number(
                    (u.number(u.at(target_obj, key_at)?))
                        * (u.number(u.send(
                            u.class("Math")?,
                            "max",
                            &[
                                Number(0.0),
                                Number((1.0) - (u.number(u.at(sums, Number(114.0))?))),
                            ],
                        )?)),
                ),
            )?
        };
        if u.truth(u.send(
            this,
            "has",
            &[u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?],
        )?) {
            {
                let target_obj = u.get(this, "values")?;
                let key_at = u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?;
                u.put(
                    target_obj,
                    key_at,
                    Number(
                        (u.number(u.at(target_obj, key_at)?))
                            * (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    Number(0.0),
                                    Number((1.0) - (u.number(u.at(sums, Number(114.0))?))),
                                ],
                            )?)),
                    ),
                )?
            };
        }
        let mut id = Number(f64::from(u.int(Number(146.0))));
        while u.compare(id, Number(151.0), Comparison::LessEqual) {
            u.iteration()?;
            if u.truth(u.send(this, "has", &[id])?) {
                {
                    let target_obj = u.get(this, "values")?;
                    let key_at = id;
                    u.put(
                        target_obj,
                        key_at,
                        Number(
                            (u.number(u.at(target_obj, key_at)?))
                                * (u.number(u.send(
                                    u.class("Math")?,
                                    "max",
                                    &[Number(0.0), u.plus(Number(1.0), u.at(sums, Number(115.0))?)],
                                )?)),
                        ),
                    )?
                };
            }
            id = Number(f64::from(u.int(Number((u.number(id)) + 1.0))));
        }
        if u.truth(u.send(
            this,
            "has",
            &[u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?],
        )?) {
            {
                let target_obj = u.get(this, "values")?;
                let key_at = u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?;
                u.put(
                    target_obj,
                    key_at,
                    Number(
                        (u.number(u.at(target_obj, key_at)?))
                            * (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[Number(0.0), u.plus(Number(1.0), u.at(sums, Number(119.0))?)],
                            )?)),
                    ),
                )?
            };
        }
        Ok(Undefined)
    }

    fn has(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.at(u.get(this, "values")?, id)? != Undefined))
    }

    fn decimals(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        Ok(Number(f64::from(u.int(
            if (u.compare(n, Number(0.0), Comparison::Greater))
                && (u.compare(n, Number(0.1), Comparison::Less))
            {
                Number(3.0)
            } else {
                Number(2.0)
            },
        ))))
    }

    fn number(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "fixed",
                &[n, u.send(this, "decimals", &[n])?],
            )?,
            Kind::String,
        ))
    }

    fn shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        let digits = Number(f64::from(u.int(Value::arg(args, 2))));
        Ok(u.coerce(
            if (!u.get(this, "base")?.missing())
                && (u.truth(u.send(
                    u.class("survarium.player.MatchEffects")?,
                    "changed",
                    &[before, after],
                )?))
            {
                u.send(
                    u.class("survarium.player.MatchEffects")?,
                    "change",
                    &[before, after, digits],
                )?
            } else {
                u.send(u.class("survarium.Util")?, "fixed", &[after, digits])?
            },
            Kind::String,
        ))
    }

    fn verdict_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        let direction = u.coerce(Value::arg(args, 2), Kind::String);
        if ((u.get(this, "base")?.missing())
            || (!(u.truth(u.send(
                u.class("survarium.player.MatchEffects")?,
                "changed",
                &[before, after],
            )?))))
            || ((!u.equals(direction, u.text("lower"))) && (!u.equals(direction, u.text("higher"))))
        {
            return Ok(Null);
        }
        Ok(u.coerce(
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "verdict",
                &[before, after, Flag(u.equals(direction, u.text("higher")))],
            )?,
            Kind::String,
        ))
    }

    fn scalar(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let key = u.coerce(Value::arg(args, 2), Kind::String);
        let direction = u.coerce(Value::arg(args, 3), Kind::String);
        let unit = u.coerce(args.get(4).copied().unwrap_or(Null), Kind::String);
        let multiplier = Number(u.number(args.get(5).copied().unwrap_or(Number(1.0))));

        if !(u.truth(u.send(this, "has", &[id])?)) {
            return Ok(Undefined);
        }
        let n = Number((u.number(u.at(u.get(this, "values")?, id)?)) * (u.number(multiplier)));
        let before = Number(u.number(if u.get(this, "base")?.missing() {
            n
        } else {
            Number((u.number(u.at(u.get(this, "base")?, id)?)) * (u.number(multiplier)))
        }));
        let text = u.coerce(
            u.send(
                this,
                "shown",
                &[
                    before,
                    n,
                    u.send(u.class("survarium.item.WeaponDetails")?, "decimals", &[n])?,
                ],
            )?,
            Kind::String,
        );
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                ("id", id),
                (
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[key],
                    )?,
                ),
                (
                    "value",
                    if unit.missing() {
                        text
                    } else {
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[unit, text],
                        )?
                    },
                ),
                (
                    "verdict",
                    u.send(this, "verdictOf", &[before, n, direction])?,
                ),
                (
                    "comparison",
                    if u.equals(direction, u.text("neutral")) {
                        u.record(&[("kind", u.text("neutral"))])
                    } else {
                        u.record(&[
                            ("kind", direction),
                            (
                                "value",
                                Number(u.number(u.send(
                                    u.class("survarium.item.WeaponDetails")?,
                                    "number",
                                    &[n],
                                )?)),
                            ),
                        ])
                    },
                ),
            ])],
        )?;
        Ok(Undefined)
    }

    fn chamber(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let other = Value::arg(args, 1);

        let label = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_weapon_chamber")],
            )?,
            Kind::String,
        );
        if !(u.truth(u.send(
            this,
            "has",
            &[u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?],
        )?)) {
            if (!other.missing())
                && (u.truth(u.send(
                    other,
                    "has",
                    &[u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?],
                )?))
            {
                u.send(
                    result,
                    "push",
                    &[u.record(&[
                        ("kind", u.text("stat")),
                        (
                            "id",
                            u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                        ),
                        ("label", label),
                        ("value", u.text("–")),
                        ("comparison", u.record(&[("kind", u.text("neutral"))])),
                    ])],
                )?;
            }
            return Ok(Undefined);
        }
        let modified = u.coerce(
            u.send(
                u.class("survarium.item.WeaponDetails")?,
                "number",
                &[u.at(
                    u.get(this, "values")?,
                    u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                )?],
            )?,
            Kind::String,
        );
        let before = Number(u.number(if u.get(this, "base")?.missing() {
            u.at(
                u.get(this, "values")?,
                u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
            )?
        } else {
            u.at(
                u.get(this, "base")?,
                u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
            )?
        }));
        let value = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_seconds"),
                    u.send(
                        this,
                        "shown",
                        &[
                            before,
                            u.at(
                                u.get(this, "values")?,
                                u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                            )?,
                            u.send(
                                u.class("survarium.item.WeaponDetails")?,
                                "decimals",
                                &[u.at(
                                    u.get(this, "values")?,
                                    u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                                )?],
                            )?,
                        ],
                    )?,
                ],
            )?,
            Kind::String,
        );
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                (
                    "id",
                    u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                ),
                ("label", label),
                ("value", value),
                (
                    "verdict",
                    u.send(
                        this,
                        "verdictOf",
                        &[
                            before,
                            u.at(
                                u.get(this, "values")?,
                                u.get(u.class("survarium.item.WeaponDetails")?, "CHAMBER")?,
                            )?,
                            u.text("lower"),
                        ],
                    )?,
                ),
                (
                    "comparison",
                    u.record(&[
                        ("kind", u.text("lower")),
                        ("value", Number(u.number(modified))),
                    ]),
                ),
            ])],
        )?;
        Ok(Undefined)
    }

    fn round_stats_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "fixed",
                &[u.send(u.class("Math")?, "round", &[n])?, Number(0.0)],
            )?,
            Kind::String,
        ))
    }

    fn round_stats_callback_2(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(
            !(u.truth(u.builtin(
                Builtin::IsNan,
                &[Number(
                    (u.number(u.path(outer, &["$this", "damage"])?))
                        * (u.number(u.get(round, "damage")?)),
                )],
            )?)),
        ))
    }

    fn round_stats_callback_3(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                outer,
                "whole",
                &[Number(
                    (u.number(u.path(outer, &["$this", "damage"])?))
                        * (u.number(u.get(round, "damage")?)),
                )],
            )?,
            Kind::String,
        ))
    }

    fn round_stats_callback_4(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.path(outer, &["$this", "damage"])?)) * (u.number(u.get(round, "damage")?)),
        ))
    }

    fn round_stats_callback_5(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(
            !(u.truth(u.builtin(
                Builtin::IsNan,
                &[Number(
                    (u.number(u.path(outer, &["$this", "arp"])?))
                        * (u.number(u.get(round, "arp")?)),
                )],
            )?)),
        ))
    }

    fn round_stats_callback_6(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                outer,
                "whole",
                &[Number(
                    (u.number(u.path(outer, &["$this", "arp"])?))
                        * (u.number(u.get(round, "arp")?)),
                )],
            )?,
            Kind::String,
        ))
    }

    fn round_stats_callback_7(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.path(outer, &["$this", "arp"])?)) * (u.number(u.get(round, "arp")?)),
        ))
    }

    fn round_stats_callback_8(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(
            !(u.truth(u.builtin(Builtin::IsNan, &[u.get(round, "speed")?])?)),
        ))
    }

    fn round_stats_callback_9(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_mps"),
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[u.get(round, "speed")?, Number(0.0)],
                    )?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn round_stats_callback_10(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Number(u.number(u.get(round, "speed")?)))
    }

    fn round_stats_callback_11(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(!u.get(round, "pierce")?.missing()))
    }

    fn round_stats_callback_12(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.class("survarium.item.PierceLine")?,
                "text",
                &[u.get(round, "pierce")?],
            )?,
            Kind::String,
        ))
    }

    fn round_stats_callback_13(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Number(u.number(u.send(
            u.class("survarium.item.PierceLine")?,
            "score",
            &[u.get(round, "pierce")?],
        )?)))
    }

    fn round_stats(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("whole", Null)]);

        let names = u.send(
            u.class("survarium.data.PropertiesDescriptor")?,
            "getPropertiesDescriptor",
            &[u.text("properties")],
        )?;
        u.set(scope, "whole", u.bind(scope, round_stats_callback))?;
        Ok(u.list(&[
            u.list(&[
                u.get(u.class("survarium.item.WeaponDetails")?, "DAMAGE")?,
                u.get(
                    u.send(
                        names,
                        "getPropertyDescription",
                        &[u.get(u.class("survarium.item.WeaponDetails")?, "DAMAGE")?],
                    )?,
                    "prop_name",
                )?,
                u.bind(scope, round_stats_callback_2),
                u.bind(scope, round_stats_callback_3),
                u.bind(scope, round_stats_callback_4),
            ]),
            u.list(&[
                u.get(u.class("survarium.item.WeaponDetails")?, "ARP")?,
                u.get(
                    u.send(
                        names,
                        "getPropertyDescription",
                        &[u.get(u.class("survarium.item.WeaponDetails")?, "ARP")?],
                    )?,
                    "prop_name",
                )?,
                u.bind(scope, round_stats_callback_5),
                u.bind(scope, round_stats_callback_6),
                u.bind(scope, round_stats_callback_7),
            ]),
            u.list(&[
                u.get(u.class("survarium.item.WeaponDetails")?, "SPEED")?,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_inv_bullet_speed")],
                )?,
                u.bind(scope, round_stats_callback_8),
                u.bind(scope, round_stats_callback_9),
                u.bind(scope, round_stats_callback_10),
            ]),
            u.list(&[
                Number(174.0),
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_inv_material_pierce")],
                )?,
                u.bind(scope, round_stats_callback_11),
                u.bind(scope, round_stats_callback_12),
                u.bind(scope, round_stats_callback_13),
            ]),
        ]))
    }

    fn best_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let rounds = Value::arg(args, 0);
        let stat = Value::arg(args, 1);

        let mut round: Value;
        let mut best = Null;
        {
            let iteration_values = rounds;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                round = u.at(iteration_values, key_of)?;
                if (u.truth(u.call(u.at(stat, Number(2.0))?, &[round])?))
                    && ((best.missing())
                        || (u.compare(
                            u.call(u.at(stat, Number(4.0))?, &[round])?,
                            u.call(u.at(stat, Number(4.0))?, &[best])?,
                            Comparison::Greater,
                        )))
                {
                    best = round;
                }
            }
        }
        Ok(best)
    }

    fn score_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rounds = Value::arg(args, 0);
        let stat = Value::arg(args, 1);

        let best = u.send(this, "bestOf", &[rounds, stat])?;
        Ok(Number(u.number(if best.missing() {
            Number(f64::NAN)
        } else {
            u.call(u.at(stat, Number(4.0))?, &[best])?
        })))
    }

    fn stat_row(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let id = u.coerce(Value::arg(args, 1), Kind::String);
        let label = u.coerce(Value::arg(args, 2), Kind::String);
        let stat = Value::arg(args, 3);
        let round = Value::arg(args, 4);
        let against = Number(u.number(Value::arg(args, 5)));
        let child = Flag(u.truth(args.get(6).copied().unwrap_or(Flag(false))));
        let before = args.get(7).copied().unwrap_or(Null);

        if round.missing() {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("kind", u.text("stat")),
                    ("id", id),
                    ("label", label),
                    ("value", u.text("–")),
                    ("child", child),
                    ("comparison", u.record(&[("kind", u.text("neutral"))])),
                ])],
            )?;
            return Ok(Undefined);
        }
        let mut value = u.coerce(u.call(u.at(stat, Number(3.0))?, &[round])?, Kind::String);
        let original = u.coerce(
            if (!before.missing()) && (u.truth(u.call(u.at(stat, Number(2.0))?, &[before])?)) {
                u.call(u.at(stat, Number(3.0))?, &[before])?
            } else {
                Null
            },
            Kind::String,
        );
        let changed = Flag(u.truth({
            let test = Flag(!original.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(original, value))
            }
        }));
        if u.truth(changed) {
            if (u.equals(u.at(stat, Number(0.0))?, Number(174.0)))
                && (u.equals(
                    u.path(before, &["pierce", "key"])?,
                    u.path(round, &["pierce", "key"])?,
                ))
            {
                value = u.coerce(
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_unit_percent"),
                            u.path(round, &["pierce", "percent"])?,
                        ],
                    )?,
                    Kind::String,
                );
            }
            value = u.coerce(u.add(&[original, u.text(" -> "), value]), Kind::String);
        }
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                ("id", id),
                ("label", label),
                ("value", value),
                (
                    "verdict",
                    if u.truth(changed) {
                        u.send(
                            u.class("survarium.player.MatchEffects")?,
                            "verdict",
                            &[
                                u.call(u.at(stat, Number(4.0))?, &[before])?,
                                u.call(u.at(stat, Number(4.0))?, &[round])?,
                                Flag(true),
                            ],
                        )?
                    } else {
                        Null
                    },
                ),
                ("child", child),
                (
                    "comparison",
                    if u.truth(u.builtin(Builtin::IsNan, &[against])?) {
                        u.record(&[("kind", u.text("neutral"))])
                    } else {
                        u.record(&[
                            ("kind", u.text("higher")),
                            ("value", u.call(u.at(stat, Number(4.0))?, &[round])?),
                            ("against", against),
                        ])
                    },
                ),
            ])],
        )?;
        Ok(Undefined)
    }

    fn round_stat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let other = Value::arg(args, 1);
        let stat = Value::arg(args, 2);
        let split = Flag(u.truth(Value::arg(args, 3)));

        let own: Value;
        let card: Value;
        let mine = u.send(this, "kinds", &[])?;
        let theirs = if other.missing() {
            Null
        } else {
            u.send(other, "kinds", &[])?
        };
        let best = Number(u.number(if other.missing() {
            Number(f64::NAN)
        } else {
            u.send(
                u.class("survarium.item.WeaponDetails")?,
                "scoreOf",
                &[
                    if theirs.missing() {
                        u.get(other, "rounds")?
                    } else {
                        u.get(theirs, "slug")?
                    },
                    stat,
                ],
            )?
        }));
        if !(u.truth(split)) {
            own = u.send(
                u.class("survarium.item.WeaponDetails")?,
                "bestOf",
                &[
                    if mine.missing() {
                        u.get(this, "rounds")?
                    } else {
                        u.get(mine, "slug")?
                    },
                    stat,
                ],
            )?;
            card = if u.get(this, "ownRounds")?.missing() {
                Null
            } else {
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "bestOf",
                    &[
                        u.send(
                            u.class("survarium.item.WeaponDetails")?,
                            "sameKind",
                            &[
                                u.get(this, "ownRounds")?,
                                u.at(u.get(this, "rounds")?, Number(0.0))?,
                            ],
                        )?,
                        stat,
                    ],
                )?
            };
            if (!own.missing()) || (!(u.truth(u.builtin(Builtin::IsNan, &[best])?))) {
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "statRow",
                    &[
                        result,
                        u.string(u.at(stat, Number(0.0))?),
                        u.at(stat, Number(1.0))?,
                        stat,
                        own,
                        best,
                        Flag(false),
                        card,
                    ],
                )?;
            }
            return Ok(Undefined);
        }
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                ("id", u.string(u.at(stat, Number(0.0))?)),
                ("label", u.at(stat, Number(1.0))?),
                ("value", u.text("")),
                ("comparison", u.record(&[("kind", u.text("neutral"))])),
            ])],
        )?;
        u.send(
            u.class("survarium.item.WeaponDetails")?,
            "statRow",
            &[
                result,
                u.plus(u.at(stat, Number(0.0))?, u.text("/buckshot")),
                u.plus(
                    u.text("• "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_ammo_buckshot")],
                    )?,
                ),
                stat,
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "bestOf",
                    &[u.get(mine, "buckshot")?, stat],
                )?,
                if theirs.missing() {
                    Number(f64::NAN)
                } else {
                    u.send(
                        u.class("survarium.item.WeaponDetails")?,
                        "scoreOf",
                        &[u.get(theirs, "buckshot")?, stat],
                    )?
                },
                Flag(true),
            ],
        )?;
        u.send(
            u.class("survarium.item.WeaponDetails")?,
            "statRow",
            &[
                result,
                u.plus(u.at(stat, Number(0.0))?, u.text("/slug")),
                u.plus(
                    u.text("• "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_ammo_slug")],
                    )?,
                ),
                stat,
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "bestOf",
                    &[u.get(mine, "slug")?, stat],
                )?,
                best,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn same_kind(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rounds = Value::arg(args, 0);
        let round = Value::arg(args, 1);

        let both = u.send(this, "kindsOf", &[rounds])?;
        Ok(if both.missing() {
            rounds
        } else {
            if u.compare(u.get(round, "pellets")?, Number(1.0), Comparison::Greater) {
                u.get(both, "buckshot")?
            } else {
                u.get(both, "slug")?
            }
        })
    }

    fn kinds(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.item.WeaponDetails")?,
            "kindsOf",
            &[u.get(this, "rounds")?],
        )
    }

    fn kinds_of_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(u.compare(
            u.get(round, "pellets")?,
            Number(1.0),
            Comparison::Greater,
        )))
    }

    fn kinds_of_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let round = Value::arg(args, 0);
        Ok(Flag(
            !(u.compare(u.get(round, "pellets")?, Number(1.0), Comparison::Greater)),
        ))
    }

    fn kinds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let rounds = Value::arg(args, 0);

        let buckshot = u.send(rounds, "filter", &[u.bind(scope, kinds_of_callback)])?;
        let slug = u.send(rounds, "filter", &[u.bind(scope, kinds_of_callback_2)])?;
        Ok(
            if (u.truth(u.get(buckshot, "length")?)) && (u.truth(u.get(slug, "length")?)) {
                u.record(&[("buckshot", buckshot), ("slug", slug)])
            } else {
                Null
            },
        )
    }

    fn shot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let other = Value::arg(args, 1);

        let label = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_weapon_shot_clear")],
            )?,
            Kind::String,
        );
        if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "heard")?])?) {
            if (!other.missing())
                && (!(u.truth(u.builtin(Builtin::IsNan, &[u.get(other, "heard")?])?)))
            {
                u.send(
                    result,
                    "push",
                    &[u.record(&[
                        ("kind", u.text("stat")),
                        (
                            "id",
                            u.get(u.class("survarium.item.WeaponDetails")?, "SHOT")?,
                        ),
                        ("label", label),
                        ("value", u.text("–")),
                        ("comparison", u.record(&[("kind", u.text("neutral"))])),
                    ])],
                )?;
            }
            return Ok(Undefined);
        }
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                (
                    "id",
                    u.get(u.class("survarium.item.WeaponDetails")?, "SHOT")?,
                ),
                ("label", label),
                (
                    "value",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_unit_meters"),
                            u.send(
                                this,
                                "shown",
                                &[u.get(this, "ownHeard")?, u.get(this, "heard")?, Number(0.0)],
                            )?,
                        ],
                    )?,
                ),
                (
                    "verdict",
                    u.send(
                        this,
                        "verdictOf",
                        &[
                            u.get(this, "ownHeard")?,
                            u.get(this, "heard")?,
                            u.text("lower"),
                        ],
                    )?,
                ),
                (
                    "comparison",
                    u.record(&[("kind", u.text("lower")), ("value", u.get(this, "heard")?)]),
                ),
            ])],
        )?;
        Ok(Undefined)
    }

    fn tactical(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let other = Value::arg(args, 1);
        if u.truth(u.send(
            this,
            "has",
            &[u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?],
        )?) {
            u.send(
                this,
                "scalar",
                &[
                    result,
                    u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?,
                    u.text("st_srp_weapon_reload_tactical"),
                    u.text("lower"),
                    u.text("st_srp_unit_seconds"),
                ],
            )?;
        } else if (!other.missing())
            && (u.truth(u.send(
                other,
                "has",
                &[u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?],
            )?))
        {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("kind", u.text("stat")),
                    (
                        "id",
                        u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?,
                    ),
                    (
                        "label",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_weapon_reload_tactical")],
                        )?,
                    ),
                    ("value", u.text("-")),
                    ("comparison", u.record(&[("kind", u.text("neutral"))])),
                ])],
            )?;
        }
        Ok(Undefined)
    }

    fn recoil_number(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(u.class("survarium.Util")?, "fixed", &[n, Number(3.0)])?,
            Kind::String,
        ))
    }

    fn kick_range(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let key = u.coerce(Value::arg(args, 2), Kind::String);
        let low = Value::arg(args, 3);
        let high = Value::arg(args, 4);
        let comparison = Value::arg(args, 5);

        let low_digits: Value;
        let high_digits: Value;
        let mut value = u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "recoilNumber",
                    &[u.at(low, Number(1.0))?],
                )?,
                u.text("…"),
                u.send(
                    u.class("survarium.item.WeaponDetails")?,
                    "recoilNumber",
                    &[u.at(high, Number(1.0))?],
                )?,
            ]),
            Kind::String,
        );
        let mut verdict = Null;
        if (!u.get(this, "base")?.missing())
            && ((u.truth(u.send(
                u.class("survarium.player.MatchEffects")?,
                "changed",
                &[u.at(low, Number(0.0))?, u.at(low, Number(1.0))?],
            )?)) || (u.truth(u.send(
                u.class("survarium.player.MatchEffects")?,
                "changed",
                &[u.at(high, Number(0.0))?, u.at(high, Number(1.0))?],
            )?)))
        {
            low_digits = Number(f64::from(u.int(u.send(
                u.class("survarium.player.MatchEffects")?,
                "decimalsFor",
                &[
                    u.at(low, Number(0.0))?,
                    u.at(low, Number(1.0))?,
                    Number(2.0),
                ],
            )?)));
            high_digits = Number(f64::from(u.int(u.send(
                u.class("survarium.player.MatchEffects")?,
                "decimalsFor",
                &[
                    u.at(high, Number(0.0))?,
                    u.at(high, Number(1.0))?,
                    Number(2.0),
                ],
            )?)));
            value = u.coerce(
                u.add(&[
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[u.at(low, Number(0.0))?, low_digits],
                    )?,
                    u.text("…"),
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[u.at(high, Number(0.0))?, high_digits],
                    )?,
                    u.text(" -> "),
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[u.at(low, Number(1.0))?, low_digits],
                    )?,
                    u.text("…"),
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[u.at(high, Number(1.0))?, high_digits],
                    )?,
                ]),
                Kind::String,
            );
            verdict = u.coerce(
                u.send(
                    u.class("survarium.player.MatchEffects")?,
                    "verdict",
                    &[
                        u.plus(
                            u.send(u.class("Math")?, "abs", &[u.at(low, Number(0.0))?])?,
                            u.send(u.class("Math")?, "abs", &[u.at(high, Number(0.0))?])?,
                        ),
                        u.plus(
                            u.send(u.class("Math")?, "abs", &[u.at(low, Number(1.0))?])?,
                            u.send(u.class("Math")?, "abs", &[u.at(high, Number(1.0))?])?,
                        ),
                        Flag(false),
                    ],
                )?,
                Kind::String,
            );
        }
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                ("id", id),
                (
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[key],
                    )?,
                ),
                ("value", value),
                ("verdict", verdict),
                ("comparison", comparison),
            ])],
        )?;
        Ok(Undefined)
    }

    fn variability(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let key = u.coerce(Value::arg(args, 2), Kind::String);
        let variance = Value::arg(args, 3);

        let value =
            Number(u.number(u.send(u.class("Math")?, "sqrt", &[u.at(variance, Number(1.0))?])?));
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("stat")),
                ("id", id),
                (
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[key],
                    )?,
                ),
                (
                    "value",
                    u.send(
                        this,
                        "shown",
                        &[
                            u.send(u.class("Math")?, "sqrt", &[u.at(variance, Number(0.0))?])?,
                            value,
                            Number(3.0),
                        ],
                    )?,
                ),
                (
                    "verdict",
                    u.send(
                        this,
                        "verdictOf",
                        &[
                            u.send(u.class("Math")?, "sqrt", &[u.at(variance, Number(0.0))?])?,
                            value,
                            u.text("lower"),
                        ],
                    )?,
                ),
                (
                    "comparison",
                    u.record(&[
                        ("kind", u.text("lower")),
                        (
                            "value",
                            Number(u.number(u.send(
                                u.class("survarium.item.WeaponDetails")?,
                                "recoilNumber",
                                &[value],
                            )?)),
                        ),
                    ]),
                ),
            ])],
        )?;
        Ok(Undefined)
    }

    fn both(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let figure = Value::arg(args, 0);
        Ok(u.list(&[
            u.call(
                figure,
                &[if u.get(this, "base")?.missing() {
                    u.get(this, "values")?
                } else {
                    u.get(this, "base")?
                }],
            )?,
            u.call(figure, &[u.get(this, "values")?])?,
        ]))
    }

    fn recoil_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(u.number(u.at(v, Number(146.0))?)))
    }

    fn recoil_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(u.number(u.at(v, Number(147.0))?)))
    }

    fn recoil_callback_3(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.send(
                u.class("Math")?,
                "pow",
                &[
                    Number(
                        (u.number(u.at(v, Number(147.0))?)) - (u.number(u.at(v, Number(146.0))?)),
                    ),
                    Number(2.0),
                ],
            )?)) / (12.0),
        ))
    }

    fn recoil_callback_4(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.at(v, Number(150.0))?)) - (u.number(u.at(v, Number(149.0))?)),
        ))
    }

    fn recoil_callback_5(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.at(v, Number(151.0))?)) - (u.number(u.at(v, Number(148.0))?)),
        ))
    }

    fn recoil_callback_6(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.plus(
                u.send(
                    u.class("Math")?,
                    "pow",
                    &[
                        Number(
                            (u.number(u.at(v, Number(149.0))?))
                                - (u.number(u.at(v, Number(148.0))?)),
                        ),
                        Number(2.0),
                    ],
                )?,
                u.send(
                    u.class("Math")?,
                    "pow",
                    &[
                        Number(
                            (u.number(u.at(v, Number(151.0))?))
                                - (u.number(u.at(v, Number(150.0))?)),
                        ),
                        Number(2.0),
                    ],
                )?,
            ))) / (12.0),
        ))
    }

    fn recoil(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let result = Value::arg(args, 0);
        if ((u.truth(u.send(this, "has", &[Number(146.0)])?))
            && (u.truth(u.send(this, "has", &[Number(147.0)])?)))
            && (u.compare(
                u.at(u.get(this, "values")?, Number(146.0))?,
                u.at(u.get(this, "values")?, Number(147.0))?,
                Comparison::LessEqual,
            ))
        {
            u.send(
                this,
                "kickRange",
                &[
                    result,
                    Number(146.0),
                    u.text("st_srp_weapon_kick_up"),
                    u.send(this, "both", &[u.bind(scope, recoil_callback)])?,
                    u.send(this, "both", &[u.bind(scope, recoil_callback_2)])?,
                    u.record(&[
                        ("kind", u.text("lower-range")),
                        (
                            "low",
                            Number(u.number(u.send(
                                u.class("survarium.item.WeaponDetails")?,
                                "recoilNumber",
                                &[u.at(u.get(this, "values")?, Number(146.0))?],
                            )?)),
                        ),
                        (
                            "high",
                            Number(u.number(u.send(
                                u.class("survarium.item.WeaponDetails")?,
                                "recoilNumber",
                                &[u.at(u.get(this, "values")?, Number(147.0))?],
                            )?)),
                        ),
                    ]),
                ],
            )?;
            u.send(
                this,
                "variability",
                &[
                    result,
                    Number(147.0),
                    u.text("st_srp_weapon_kick_up_variability"),
                    u.send(this, "both", &[u.bind(scope, recoil_callback_3)])?,
                ],
            )?;
        }
        if (((((u.truth(u.send(this, "has", &[Number(148.0)])?))
            && (u.truth(u.send(this, "has", &[Number(149.0)])?)))
            && (u.truth(u.send(this, "has", &[Number(150.0)])?)))
            && (u.truth(u.send(this, "has", &[Number(151.0)])?)))
            && (u.compare(
                u.at(u.get(this, "values")?, Number(148.0))?,
                u.at(u.get(this, "values")?, Number(149.0))?,
                Comparison::LessEqual,
            )))
            && (u.compare(
                u.at(u.get(this, "values")?, Number(150.0))?,
                u.at(u.get(this, "values")?, Number(151.0))?,
                Comparison::LessEqual,
            ))
        {
            u.send(
                this,
                "kickRange",
                &[
                    result,
                    Number(148.0),
                    u.text("st_srp_weapon_kick_side"),
                    u.send(this, "both", &[u.bind(scope, recoil_callback_4)])?,
                    u.send(this, "both", &[u.bind(scope, recoil_callback_5)])?,
                    u.record(&[("kind", u.text("neutral"))]),
                ],
            )?;
            u.send(
                this,
                "variability",
                &[
                    result,
                    Number(149.0),
                    u.text("st_srp_weapon_kick_side_variability"),
                    u.send(this, "both", &[u.bind(scope, recoil_callback_6)])?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let expanded = Flag(u.truth(Value::arg(args, 0)));
        let other = args.get(1).copied().unwrap_or(Null);

        let result = u.list(&[u.record(&[
            ("kind", u.text("heading")),
            (
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_weapon_stats")],
                )?,
            ),
        ])]);
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(138.0),
                if u.truth(u.send(
                    this,
                    "has",
                    &[u.get(u.class("survarium.item.WeaponDetails")?, "TACTICAL")?],
                )?) {
                    u.text("st_srp_weapon_reload_empty")
                } else {
                    u.text("st_srp_weapon_reload")
                },
                u.text("lower"),
                u.text("st_srp_unit_seconds"),
            ],
        )?;
        u.send(this, "tactical", &[result, other])?;
        u.send(this, "chamber", &[result, other])?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(139.0),
                u.text("st_srp_weapon_full_damage"),
                u.text("higher"),
                u.text("st_srp_unit_meters"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(140.0),
                u.text("st_srp_weapon_minimum_damage_from"),
                u.text("higher"),
                u.text("st_srp_unit_meters"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(141.0),
                u.text("st_srp_weapon_minimum_damage"),
                u.text("higher"),
                u.text("st_srp_unit_percent"),
                Number(100.0),
            ],
        )?;
        let stats = u.send(this, "roundStats", &[])?;
        let split = Flag(u.truth({
            let test = Flag(!u.send(this, "kinds", &[])?.missing());
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(other.missing());
                    if u.truth(test) {
                        test
                    } else {
                        Flag(!u.send(other, "kinds", &[])?.missing())
                    }
                }
            }
        }));
        let mut at = Number(f64::from(u.int(if u.truth(split) {
            Number(0.0)
        } else {
            Number(2.0)
        })));
        while u.compare(at, u.get(stats, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(this, "roundStat", &[result, other, u.at(stats, at)?, split])?;
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        u.send(this, "shot", &[result, other])?;
        if !(u.truth(expanded)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("kind", u.text("hint")),
                    (
                        "text",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_weapon_shift_hint")],
                        )?,
                    ),
                ])],
            )?;
            return Ok(result);
        }
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(142.0),
                u.text("st_srp_weapon_draw_time"),
                u.text("lower"),
                u.text("st_srp_unit_seconds"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(143.0),
                u.text("st_srp_weapon_holster_time"),
                u.text("lower"),
                u.text("st_srp_unit_seconds"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(144.0),
                u.text("st_srp_weapon_aim_zoom"),
                u.text("neutral"),
                u.text("st_srp_unit_times"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(145.0),
                u.text("st_srp_weapon_stamina_damage"),
                u.text("higher"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(152.0),
                u.text("st_srp_weapon_hip_spread"),
                u.text("lower"),
                u.text("st_srp_unit_times"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(158.0),
                u.text("st_srp_weapon_sway_cycle"),
                u.text("neutral"),
                u.text("st_srp_unit_seconds"),
            ],
        )?;
        u.send(
            result,
            "push",
            &[u.record(&[
                ("kind", u.text("heading")),
                (
                    "text",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_weapon_recoil_heading")],
                    )?,
                ),
            ])],
        )?;
        u.send(this, "recoil", &[result])?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(153.0),
                u.text("st_srp_weapon_spread_per_shot"),
                u.text("lower"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(154.0),
                u.text("st_srp_weapon_spread_recovery"),
                u.text("higher"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(155.0),
                u.text("st_srp_weapon_spread_growth"),
                u.text("lower"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(159.0),
                u.text("st_srp_weapon_spread_max"),
                u.text("lower"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(156.0),
                u.text("st_srp_weapon_sway_horizontal"),
                u.text("lower"),
            ],
        )?;
        u.send(
            this,
            "scalar",
            &[
                result,
                Number(157.0),
                u.text("st_srp_weapon_sway_vertical"),
                u.text("lower"),
            ],
        )?;
        Ok(result)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FIRST", Number(138.0))?;
        u.set(this, "LAST", Number(160.0))?;
        u.set(this, "CHAMBER", Number(160.0))?;
        u.set(this, "TACTICAL", Number(162.0))?;
        u.set(this, "DAMAGE", Number(1.0))?;
        u.set(this, "ARP", Number(3.0))?;
        u.set(this, "ROUND_DAMAGE", Number(21.0))?;
        u.set(this, "ROUND_ARP", Number(22.0))?;
        u.set(this, "SPEED", Number(163.0))?;
        u.set(this, "PELLETS", Number(165.0))?;
        u.set(this, "WALL", Number(192.0))?;
        u.set(this, "SHOT", u.text("shot"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "rounds", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "values", data)?;
        Ok(Undefined)
    }
}

pub mod weapon_movement {
    use super::*;
    pub const WEAPON_MOVEMENT: Panel = Panel {
        name: "survarium.item.WeaponMovement",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PROP_ID", Kind::Uint),
            Method("expose", expose),
            Method("inMatch", in_match),
            Method("percent", percent),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn expose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut prop: Value;
        let mut amount: Value;
        if (!(u.truth(u.get(item, "isWeapon")?))) || (u.get(item, "properties")?.missing()) {
            return Ok(Undefined);
        }
        let properties = u.list(&[]);
        let defaults = u.send(u.get(item, "modifiersDefault")?, "concat", &[])?;
        {
            let iteration_values = u.get(item, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if !u.equals(u.get(prop, "prop_id")?, u.get(this, "PROP_ID")?) {
                    u.send(properties, "push", &[prop])?;
                    continue;
                }
                amount = Number(u.number(u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "value",
                    &[prop],
                )?));
                if (u.truth(u.builtin(Builtin::IsFinite, &[amount])?))
                    && (!u.equals(amount, Number(0.0)))
                {
                    u.send(
                        defaults,
                        "push",
                        &[u.record(&[
                            ("state", Number(0.0)),
                            ("isDefault", Flag(true)),
                            ("icon", Number(11.0)),
                            (
                                "props",
                                u.list(&[u.record(&[
                                    ("prop_id", u.get(this, "PROP_ID")?),
                                    ("prop_value", amount),
                                ])]),
                            ),
                        ])],
                    )?;
                }
            }
        }
        u.set(item, "properties", properties)?;
        u.set(item, "modifiersDefault", defaults)?;
        u.set(item, "modifiers", defaults)?;
        Ok(Undefined)
    }

    fn in_match(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let modifier = Value::arg(args, 1);
        let effects = Value::arg(args, 2);

        let better: Value;

        let props = u.cast(u.get(modifier, "props")?, u.class("Array")?);
        if ((((!(u.truth(u.get(item, "isWeapon")?)))
            || (!(u.truth(u.get(modifier, "isDefault")?))))
            || (props.missing()))
            || (!u.equals(u.get(props, "length")?, Number(1.0))))
            || (!u.equals(
                u.get(u.at(props, Number(0.0))?, "prop_id")?,
                u.get(this, "PROP_ID")?,
            ))
        {
            return Ok(u.coerce(u.get(modifier, "textValue")?, Kind::String));
        }
        let before = Number(u.number(u.send(
            u.class("survarium.item.ModificationRolls")?,
            "value",
            &[u.at(props, Number(0.0))?],
        )?));
        let after = Number(u.number(u.send(effects, "weaponMovement", &[before])?));
        let description = u.send(
            u.send(
                u.class("survarium.data.PropertiesDescriptor")?,
                "getPropertiesDescriptor",
                &[u.text("properties")],
            )?,
            "getPropertyDescription",
            &[u.get(this, "PROP_ID")?],
        )?;
        if (description.missing())
            || (!(u.truth(u.send(
                u.class("survarium.player.MatchEffects")?,
                "changed",
                &[before, after],
            )?)))
        {
            return Ok(u.coerce(u.get(modifier, "textValue")?, Kind::String));
        }
        let mut current = u.coerce(u.send(this, "percent", &[after])?, Kind::String);
        if !(u.truth(u.get(u.class("MainScene")?, "isCtrl")?)) {
            better = Flag(u.equals(
                u.send(
                    u.class("survarium.player.MatchEffects")?,
                    "verdict",
                    &[
                        before,
                        after,
                        Flag(u.equals(u.get(description, "direction")?, Number(1.0))),
                    ],
                )?,
                u.text("better"),
            ));
            current = u.coerce(
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[
                        current,
                        if u.truth(better) {
                            u.text("green")
                        } else {
                            u.text("red")
                        },
                    ],
                )?,
                Kind::String,
            );
        }
        let end = u.coerce(
            if u.equals(
                u.send(
                    u.string(u.get(modifier, "textValue")?),
                    "slice",
                    &[Number(-1.0)],
                )?,
                u.text("\x0a"),
            ) {
                u.text("\x0a")
            } else {
                u.text("")
            },
            Kind::String,
        );
        Ok(u.coerce(
            u.add(&[
                u.get(description, "prop_name")?,
                u.text(": "),
                u.send(this, "percent", &[before])?,
                u.text(" -> "),
                current,
                end,
            ]),
            Kind::String,
        ))
    }

    fn percent(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.add(&[
                if u.compare(value, Number(0.0), Comparison::Greater) {
                    u.text("+")
                } else {
                    u.text("")
                },
                u.send(
                    u.class("survarium.Util")?,
                    "fixed",
                    &[Number((u.number(value)) * (100.0)), Number(2.0)],
                )?,
                u.text("%"),
            ]),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PROP_ID", Number(105.0))?;
        Ok(Undefined)
    }
}

pub mod weapon_parts {
    use super::*;
    pub const WEAPON_PARTS: Panel = Panel {
        name: "survarium.item.WeaponParts",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("guns", Kind::Reference),
            Field("slots", Kind::Reference),
            Field("magazines", Kind::Reference),
            Method("readTables", read_tables),
            Method("magazineStats", magazine_stats),
            Method("addTime", add_time),
            Method("hasSlots", has_slots),
            Method("label", label),
            Method("slotOf", slot_of),
            Method("rolls", rolls),
            Method("update", update),
        ],
        instance: &[
            Field("stock", Kind::Reference),
            Field("worn", Kind::Reference),
            Method("inSlot", in_slot),
            Method("magazine", magazine),
        ],
        start: None,
        create: Some(build),
    };

    fn read_tables(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut part: Value;
        if u.truth(u.get(this, "guns")?) {
            return Ok(Undefined);
        }
        u.set(this, "guns", u.record(&[]))?;
        u.set(this, "slots", u.record(&[]))?;
        u.set(this, "magazines", u.record(&[]))?;
        {
            let iteration_values = u.get(u.class("survarium.data.PartSlots")?, "slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if !(u.truth(u.at(u.get(this, "guns")?, u.get(row, "set")?)?)) {
                    u.put(
                        u.get(this, "guns")?,
                        u.get(row, "set")?,
                        u.record(&[("labels", u.record(&[])), ("mods", u.record(&[]))]),
                    )?;
                }
                u.put(
                    u.get(u.at(u.get(this, "guns")?, u.get(row, "set")?)?, "labels")?,
                    u.get(row, "slot")?,
                    u.get(row, "label")?,
                )?;
                {
                    let iteration_values = u.send(u.get(row, "parts")?, "split", &[u.text(",")])?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        part = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                        u.put(u.get(this, "slots")?, part, u.get(row, "slot")?)?;
                    }
                }
            }
        }
        {
            let iteration_values = u.get(u.class("survarium.data.PartMods")?, "mods")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(u.at(u.get(this, "guns")?, u.get(row, "gun")?)?, "mods")?,
                    u.get(row, "modification")?,
                    row,
                )?;
                if !u.equals(
                    u.at(u.get(this, "slots")?, u.get(row, "part")?)?,
                    Number(7.0),
                ) {
                    continue;
                }
                if !(u.truth(u.at(u.get(this, "magazines")?, u.get(row, "part")?)?)) {
                    u.put(u.get(this, "magazines")?, u.get(row, "part")?, u.list(&[]))?;
                }
                u.send(
                    u.at(u.get(this, "magazines")?, u.get(row, "part")?)?,
                    "push",
                    &[row],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn magazine_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        let host = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut candidate: Value;
        let mut fit: Value;
        let mut gun: Value;
        let mut base: Value;
        let mut prop: Value;
        let mut qualifier: Value;
        let mut change: Value;
        let mut key: Value;
        let mut split: Value;
        u.send(this, "readTables", &[])?;
        let fits = u.cast(u.at(u.get(this, "magazines")?, part)?, u.class("Array")?);
        if !(u.truth(fits)) {
            return Ok(u.list(&[]));
        }
        let result = u.list(&[]);
        let seen = u.record(&[]);
        let shared = Flag(u.truth({
            let test = Flag(u.compare(host, Number(0.0), Comparison::Less));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(u.get(fits, "length")?, Number(1.0), Comparison::Greater))
            }
        }));
        let mut mixed = Flag(false);
        if u.truth(shared) {
            {
                let iteration_values = fits;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    candidate = u.at(iteration_values, key_of)?;
                    if !(u.truth(u.get(candidate, "capacity")?)) {
                        mixed = Flag(true);
                    }
                }
            }
        }
        {
            let iteration_values = fits;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                fit = u.at(iteration_values, key_of)?;
                if (!(u.truth(u.get(fit, "capacity")?)))
                    || ((u.compare(host, Number(0.0), Comparison::GreaterEqual))
                        && (!u.equals(u.get(fit, "gun")?, host)))
                {
                    continue;
                }
                gun = u.send(
                    u.send(
                        u.class("survarium.data.ItemDescriptor")?,
                        "getItemDescriptor",
                        &[u.text("InventoryItems")],
                    )?,
                    "getItemDescription",
                    &[u.get(fit, "gun")?],
                )?;
                if !(u.truth(gun)) {
                    continue;
                }
                base = u.record(&[]);
                {
                    let iteration_values = u.get(gun, "item_properties")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        prop = u.at(iteration_values, key_of)?;
                        if ((u.equals(u.get(prop, "prop_id")?, Number(134.0)))
                            || (u.equals(u.get(prop, "prop_id")?, Number(138.0))))
                            || (u.equals(u.get(prop, "prop_id")?, Number(162.0)))
                        {
                            u.put(
                                base,
                                u.get(prop, "prop_id")?,
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?,
                            )?;
                        }
                    }
                }
                if !((u.compare(u.at(base, Number(134.0))?, Number(0.0), Comparison::Greater))
                    && (u.compare(u.at(base, Number(138.0))?, Number(0.0), Comparison::Greater)))
                {
                    continue;
                }
                qualifier = u.coerce(
                    if u.truth(mixed) {
                        u.string(u.get(gun, "name")?)
                    } else {
                        u.text("")
                    },
                    Kind::String,
                );
                change = Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (((u.number(u.get(fit, "reload_ms")?))
                                / ((1000.0) * (u.number(u.at(base, Number(138.0))?))))
                                - (1.0))
                                * (1000.0),
                        )],
                    )?)) / (10.0),
                );
                key = u.coerce(
                    u.add(&[
                        qualifier,
                        u.text("/"),
                        u.at(base, Number(134.0))?,
                        u.text("/"),
                        u.get(fit, "capacity")?,
                        u.text("/"),
                        change,
                    ]),
                    Kind::String,
                );
                if u.truth(u.at(seen, key)?) {
                    continue;
                }
                u.put(seen, key, Flag(true))?;
                if !u.equals(u.get(fit, "capacity")?, u.at(base, Number(134.0))?) {
                    u.send(
                        result,
                        "push",
                        &[u.record(&[
                            ("label", u.text("st_srp_part_magazine")),
                            ("gun", qualifier),
                            ("rounds", u.get(fit, "capacity")?),
                            (
                                "delta",
                                Number(
                                    (u.number(u.get(fit, "capacity")?))
                                        - (u.number(u.at(base, Number(134.0))?)),
                                ),
                            ),
                        ])],
                    )?;
                }
                if u.truth(shared) {
                    if !u.equals(change, Number(0.0)) {
                        u.send(
                            result,
                            "push",
                            &[u.record(&[
                                ("label", u.text("st_srp_weapon_reload")),
                                ("gun", qualifier),
                                ("percent", change),
                            ])],
                        )?;
                    }
                    continue;
                }
                split = Flag(u.truth({
                    let test = Flag(u.compare(
                        u.at(base, Number(162.0))?,
                        Number(0.0),
                        Comparison::Greater,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.at(base, Number(162.0))?, Number(1.0)))
                    }
                }));
                u.send(
                    this,
                    "addTime",
                    &[
                        result,
                        if u.truth(split) {
                            u.text("st_srp_weapon_reload_tactical")
                        } else {
                            u.text("st_srp_weapon_reload")
                        },
                        u.get(fit, "reload_ms")?,
                        u.at(base, Number(138.0))?,
                    ],
                )?;
                if u.truth(split) {
                    u.send(
                        this,
                        "addTime",
                        &[
                            result,
                            u.text("st_srp_weapon_reload_empty"),
                            u.get(fit, "reload_empty_ms")?,
                            Number(
                                (u.number(u.at(base, Number(138.0))?))
                                    * (u.number(u.at(base, Number(162.0))?)),
                            ),
                        ],
                    )?;
                }
            }
        }
        Ok(result)
    }

    fn add_time(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        let ms = Number(f64::from(u.int(Value::arg(args, 2))));
        let seconds = Number(u.number(Value::arg(args, 3)));

        let delta = Number(f64::from(u.int(Number(
            (u.number(ms))
                - (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((1000.0) * (u.number(seconds)))],
                )?)),
        ))));
        if (u.compare(ms, Number(0.0), Comparison::Greater)) && (!u.equals(delta, Number(0.0))) {
            u.send(
                rows,
                "push",
                &[u.record(&[("label", label), ("ms", ms), ("delta", delta)])],
            )?;
        }
        Ok(Undefined)
    }

    fn has_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let gun = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(this, "readTables", &[])?;
        Ok(Flag(u.has(gun, u.get(this, "guns")?)))
    }

    fn label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let gun = Number(f64::from(u.int(Value::arg(args, 0))));
        let slot = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(u.coerce(
            if u.truth(u.send(this, "hasSlots", &[gun])?) {
                u.at(u.get(u.at(u.get(this, "guns")?, gun)?, "labels")?, slot)?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn slot_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(this, "readTables", &[])?;
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.get(this, "slots")?, part)?),
        ))))))
    }

    fn in_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.get(this, "worn")?, slot)?),
        ))))))
    }

    fn rolls(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let gun = Number(f64::from(u.int(Value::arg(args, 0))));
        let rows = Value::arg(args, 1);

        let mut row: Value;
        if (!(u.truth(rows))) || (!(u.truth(u.send(this, "hasSlots", &[gun])?))) {
            return Ok(rows);
        }
        let kept = u.list(&[]);
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(row, "state")?))
                    || (!(u.truth(u.at(
                        u.get(u.at(u.get(this, "guns")?, gun)?, "mods")?,
                        u.get(row, "id")?,
                    )?)))
                {
                    u.send(kept, "push", &[row])?;
                }
            }
        }
        Ok(kept)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let value = Value::arg(args, 1);

        let mut modifier: Value;
        let mut part: Value;
        if !u.get(value, "rarity_level")?.missing() {
            u.set(item, "rank", u.get(value, "rarity_level")?)?;
        }
        let rows = u.cast(u.get(value, "modifiers")?, u.class("Array")?);
        if !(u.truth(rows)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(item, "parts")?) {
            u.set(item, "properties", u.path(item, &["parts", "stock"])?)?;
            u.set(item, "parts", Null)?;
        }
        let bonuses = u.send(this, "rolls", &[u.get(item, "dictId")?, rows])?;
        u.set(
            item,
            "modifiers",
            u.send(bonuses, "concat", &[u.get(item, "modifiersDefault")?])?,
        )?;
        if u.equals(u.get(bonuses, "length")?, u.get(rows, "length")?) {
            return Ok(Undefined);
        }
        let base = u.send(
            u.send(
                u.class("survarium.data.ItemDescriptor")?,
                "getItemDescriptor",
                &[u.text("InventoryItems")],
            )?,
            "getItemDescription",
            &[u.get(item, "dictId")?],
        )?;
        let mut rank = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(base, "rarity_level")?)))),
        ));
        u.set(
            item,
            "parts",
            u.construct(
                u.class("survarium.item.WeaponParts")?,
                &[u.get(item, "properties")?],
            )?,
        )?;
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier = u.at(iteration_values, key_of)?;
                if u.truth(u.get(modifier, "state")?) {
                    continue;
                }
                part = u.at(
                    u.get(u.at(u.get(this, "guns")?, u.get(item, "dictId")?)?, "mods")?,
                    u.get(modifier, "id")?,
                )?;
                if !(u.truth(part)) {
                    rank = Number(f64::from(u.int(Number((u.number(rank)) + 1.0))));
                    continue;
                }
                u.put(
                    u.path(item, &["parts", "worn"])?,
                    u.send(this, "slotOf", &[u.get(part, "part")?])?,
                    u.get(part, "part")?,
                )?;
                if u.compare(u.get(part, "capacity")?, Number(0.0), Comparison::Greater) {
                    u.set(
                        item,
                        "properties",
                        u.send(u.get(item, "parts")?, "magazine", &[part])?,
                    )?;
                }
            }
        }
        u.set(
            item,
            "rank",
            u.send(u.class("Math")?, "min", &[rank, Number(3.0)])?,
        )?;
        Ok(Undefined)
    }

    fn magazine(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Value::arg(args, 0);

        let mut prop: Value;
        let card = u.list(&[]);
        {
            let iteration_values = u.get(this, "stock")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if u.equals(u.get(prop, "prop_id")?, Number(134.0)) {
                    u.send(
                        card,
                        "push",
                        &[u.record(&[
                            ("prop_id", Number(134.0)),
                            ("prop_value", u.get(part, "capacity")?),
                        ])],
                    )?;
                } else if (u.equals(u.get(prop, "prop_id")?, Number(138.0)))
                    && (u.compare(u.get(part, "reload_ms")?, Number(0.0), Comparison::Greater))
                {
                    u.send(
                        card,
                        "push",
                        &[u.record(&[
                            ("prop_id", Number(138.0)),
                            (
                                "prop_value",
                                Number((u.number(u.get(part, "reload_ms")?)) / (1000.0)),
                            ),
                        ])],
                    )?;
                } else if ((u.equals(u.get(prop, "prop_id")?, Number(162.0)))
                    && (u.compare(u.get(part, "reload_ms")?, Number(0.0), Comparison::Greater)))
                    && (u.compare(
                        u.get(part, "reload_empty_ms")?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                {
                    u.send(
                        card,
                        "push",
                        &[u.record(&[
                            ("prop_id", Number(162.0)),
                            (
                                "prop_value",
                                Number(
                                    (u.number(u.get(part, "reload_empty_ms")?))
                                        / (u.number(u.get(part, "reload_ms")?)),
                                ),
                            ),
                        ])],
                    )?;
                } else {
                    u.send(card, "push", &[prop])?;
                }
            }
        }
        Ok(card)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let properties = Value::arg(args, 0);
        u.set(this, "worn", u.record(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "stock", properties)?;
        Ok(Undefined)
    }
}
