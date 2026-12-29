use super::*;

pub mod ammo_container {
    use super::*;
    pub const AMMO_CONTAINER: Panel = Panel {
        name: "survarium.ammo.AmmoContainer",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btn_apply", Kind::Reference),
            Field("btn_cancel", Kind::Reference),
            Field("maskSprite", Kind::Reference),
            Field("start_y", Kind::Number),
            Field("_shift", Kind::Int),
            Method("onFocusIn", on_focus_in),
            Method("closePopup", close_popup),
            Write("shift", set_shift),
            Read("shift", get_shift),
            Write("y", set_y),
        ],
        start: None,
        create: Some(build),
    };

    fn on_focus_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
        ) {
            u.set(u.class("MainScene")?, "activePop", this)?;
        } else if u.equals(u.get(u.class("MainScene")?, "activePop")?, this) {
            u.set(u.class("MainScene")?, "activePop", Null)?;
        }
        Ok(Undefined)
    }

    fn close_popup(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CLOSE")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn set_shift(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_shift", value)?;
        u.set(this, "y", u.plus(u.get(this, "start_y")?, value))?;
        Ok(Undefined)
    }

    fn get_shift(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_shift")?))))
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "y", value)?;
        u.set(
            u.get(this, "maskSprite")?,
            "y",
            Number(-((u.number(value)) - (u.number(u.get(this, "start_y")?)))),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        u.set(this, "start_y", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(this, "start_y", u.get(this, "y")?)?;
        u.set(this, "mask", u.get(this, "maskSprite")?)?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onFocusIn")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onFocusIn")?,
            ],
        )?;
        {
            let iteration_values = u.list(&[
                u.text("tx_total_label"),
                u.text("labelCostR"),
                u.text("labelCostP"),
                u.text("plusSprite"),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(
                    this,
                    "removeChild",
                    &[u.send(this, "getChildByName", &[row])?],
                )?;
            }
        }
        Ok(Undefined)
    }
}

pub mod ammo_share_controll {
    use super::*;
    pub const AMMO_SHARE_CONTROLL: Panel = Panel {
        name: "survarium.ammo.AmmoShareControll",
        base: "Sprite",
        interfaces: &["survarium.interfaces.IAmmoControll"],
        shared: &[],
        instance: &[
            Field("_targetAmmo", Kind::Reference),
            Field("_targetSlots", Kind::Reference),
            Field("_targetId", Kind::Int),
            Field("_compassionItems", Kind::Reference),
            Field("_inventory", Kind::Reference),
            Field("_slotsN", Kind::Int),
            Field("_slotsA", Kind::Int),
            Field("_totalAmmo1", Kind::Number),
            Field("_totalAmmo2", Kind::Number),
            Field("_activeIndex", Kind::Int),
            Field("_pdData", Kind::Reference),
            Field("_softUpdate", Kind::Boolean),
            Field("_slotItems", Kind::Reference),
            Method("setSlotTarget", set_slot_target),
            Method("registerInventory", register_inventory),
            Method("openSlots", open_slots),
            Method("reflow", reflow),
            Method("update", update),
            Method("updatePaperDollData", update_paper_doll_data),
            Method("fillSlots", fill_slots),
            Method("showShareComponent", show_share_component),
            Method("_update", _update),
            Method("findAviableItems", find_aviable_items),
        ],
        start: None,
        create: Some(build),
    };

    fn set_slot_target(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value_array = args.get(1).copied().unwrap_or(Null);
        if u.truth(value_array) {
            u.send(
                u.get(this, "_targetAmmo")?,
                "push",
                &[u.record(&[("weapon_slot", value), ("ammo_slots", value_array)])],
            )?;
        } else {
            u.send(
                u.get(this, "_targetSlots")?,
                "push",
                &[u.record(&[("slotId", value)])],
            )?;
        }
        Ok(Undefined)
    }

    fn register_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_inventory", value)?;
        u.send(
            u.get(this, "_inventory")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "CHANGE")?, u.get(this, "update")?],
        )?;
        Ok(Undefined)
    }

    fn open_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slots_n = Number(f64::from(u.int(Value::arg(args, 0))));
        let slots_a = Number(f64::from(u.int(Value::arg(args, 1))));
        u.set(
            this,
            "_slotsN",
            u.send(
                u.class("survarium.constants.ProfileSlot")?,
                "pocketCount",
                &[slots_n],
            )?,
        )?;
        _ = Number(f64::from(u.int(slots_a)));
        Ok(Undefined)
    }

    fn reflow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ind = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(-2.0))),
        ));

        u.set(
            this,
            "_activeIndex",
            if !u.equals(ind, Number(-2.0)) {
                ind
            } else {
                u.get(
                    u.cast(
                        u.get(this, "parent")?,
                        u.class("survarium.interfaces.ILocalPaperDoll")?,
                    ),
                    "selectedIndex",
                )?
            },
        )?;
        let v_ammo_share = u.send(u.class("survarium.ammo.AmmoShareLite")?, "getInstance", &[])?;
        u.set(v_ammo_share, "activeIndex", u.get(this, "_activeIndex")?)?;
        u.send(v_ammo_share, "reflowElements", &[])?;
        Ok(Undefined)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        let _ = u.coerce(args.get(1).copied().unwrap_or(u.text("null")), Kind::String);
        if (u.truth(event)) && (u.equals(u.get(event, "target")?, u.get(this, "_inventory")?)) {
            u.set(this, "_softUpdate", Flag(true))?;
        } else {
            u.set(this, "_softUpdate", Flag(false))?;
        }
        if !(u.truth(u.send(
            this,
            "hasEventListener",
            &[u.get(u.class("Event")?, "RENDER")?],
        )?)) {
            u.send(
                this,
                "addEventListener",
                &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "_update")?],
            )?;
        }
        Ok(u.text("false"))
    }

    fn update_paper_doll_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data_provider = Value::arg(args, 0);
        let slots = Value::arg(args, 1);

        let mut temp_data: Value;
        if u.truth(u.get(this, "_pdData")?) {
            u.set(u.get(this, "_pdData")?, "length", Number(0.0))?;
        }
        u.set(this, "_pdData", u.construct(u.class("Array")?, &[])?)?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(data_provider, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "_pdData")?,
                u.get(u.at(data_provider, i)?, "slotId")?,
                u.at(data_provider, i)?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        i = Number(0.0);
        while u.compare(i, u.get(slots, "length")?, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "_pdData")?, u.get(u.at(slots, i)?, "index")?)?)) {
                temp_data = u.construct(u.class("survarium.data.ItemData")?, &[])?;
                u.set(temp_data, "index", u.get(u.at(slots, i)?, "index")?)?;
                u.put(
                    u.get(this, "_pdData")?,
                    u.get(u.at(slots, i)?, "index")?,
                    temp_data,
                )?;
            } else {
                u.set(
                    u.at(u.get(this, "_pdData")?, u.get(u.at(slots, i)?, "index")?)?,
                    "index",
                    u.get(u.at(slots, i)?, "index")?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn fill_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item_data: Value;
        let l = Number(f64::from(u.int(u.path(this, &["_targetSlots", "length"])?)));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            item_data = u.at(
                u.get(this, "_pdData")?,
                u.get(u.at(u.get(this, "_targetSlots")?, i)?, "slotId")?,
            )?;
            if (u.truth(item_data)) && (u.truth(u.get(item_data, "itemId")?)) {
                u.send(u.get(this, "_slotItems")?, "push", &[item_data])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn show_share_component(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = args.first().copied().unwrap_or(Null);

        let mut v_main_slot: Value;
        let mut j: Value;
        let mut v_target_slot: Value;
        u.set(
            this,
            "_activeIndex",
            u.get(
                u.cast(
                    u.get(this, "parent")?,
                    u.class("survarium.interfaces.ILocalPaperDoll")?,
                ),
                "selectedIndex",
            )?,
        )?;
        if !(u.truth(u.path(this, &["_targetAmmo", "length"])?)) {
            return Ok(Undefined);
        }
        u.set(this, "_totalAmmo1", Number(0.0))?;
        u.set(this, "_totalAmmo2", Number(0.0))?;
        u.set(u.get(this, "_compassionItems")?, "length", Number(0.0))?;
        u.set(u.get(this, "_slotItems")?, "length", Number(0.0))?;
        u.send(
            u.get(this, "_inventory")?,
            "forEachAmmo",
            &[u.get(this, "findAviableItems")?],
        )?;
        u.send(this, "fillSlots", &[])?;
        let pp = u.cast(
            u.path(this, &["parent", "parent"])?,
            u.class("survarium.interfaces.ILocalPlayerProfile")?,
        );
        let v_ammo_share = u.cast(
            u.send(pp, "get_ammo_share", &[])?,
            u.class("survarium.ammo.AmmoShareLite")?,
        );
        u.set(
            v_ammo_share,
            "aviableWeight",
            Number(
                (u.number(u.get(u.class("survarium.controls.PlayerInfo")?, "maxWeight")?))
                    - (u.number(u.get(u.class("survarium.controls.PlayerInfo")?, "curWeight")?)),
            ),
        )?;
        u.set(
            v_ammo_share,
            "ammoBags",
            u.get(u.class("survarium.controls.PlayerInfo")?, "ammoBags")?,
        )?;
        u.set(
            v_ammo_share,
            "pocketSize",
            u.get(u.class("survarium.controls.PlayerInfo")?, "pocketSize")?,
        )?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_targetAmmo", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(i, Number(1.0)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            v_main_slot = u.at(
                u.get(this, "_pdData")?,
                u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "weapon_slot")?,
            )?;
            if (u.truth(v_main_slot)) && (u.truth(u.get(v_main_slot, "id")?)) {
                if u.truth(u.path(
                    u.at(u.get(this, "_targetAmmo")?, i)?,
                    &["ammo_slots", "length"],
                )?) {
                    j = Number(0.0);
                    while u.compare(
                        j,
                        u.path(
                            u.at(u.get(this, "_targetAmmo")?, i)?,
                            &["ammo_slots", "length"],
                        )?,
                        Comparison::Less,
                    ) {
                        u.iteration()?;
                        v_target_slot = u.at(
                            u.get(this, "_pdData")?,
                            u.at(
                                u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "ammo_slots")?,
                                j,
                            )?,
                        )?;
                        if (u.truth(v_target_slot)) && (u.truth(u.get(v_target_slot, "id")?)) {
                            {
                                let target_obj = v_ammo_share;
                                u.set(
                                    target_obj,
                                    "aviableWeight",
                                    u.plus(
                                        u.get(target_obj, "aviableWeight")?,
                                        Number(
                                            ((u.number(
                                                u.get(v_target_slot, "condition_or_stack")?,
                                            )) / (u.number(u.get(v_target_slot, "clip_size")?)))
                                                * (u.number(u.get(v_target_slot, "weight")?)),
                                        ),
                                    ),
                                )?
                            };
                        }
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    }
                } else {
                    {
                        let target_obj = v_ammo_share;
                        u.set(
                            target_obj,
                            "aviableWeight",
                            u.plus(
                                u.get(target_obj, "aviableWeight")?,
                                Number(
                                    (u.number(u.get(v_main_slot, "weight")?))
                                        * (u.number(u.get(v_main_slot, "condition_or_stack")?)),
                                ),
                            ),
                        )?
                    };
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let wp1 = u.at(
            u.get(this, "_pdData")?,
            u.get(
                u.at(u.get(this, "_targetAmmo")?, Number(0.0))?,
                "weapon_slot",
            )?,
        )?;
        let wp2 = u.at(
            u.get(this, "_pdData")?,
            u.get(
                u.at(u.get(this, "_targetAmmo")?, Number(1.0))?,
                "weapon_slot",
            )?,
        )?;
        if (((u.truth(wp1)) && (!u.get(wp1, "dictId")?.missing())) && (u.truth(wp2)))
            && (!u.get(wp2, "dictId")?.missing())
        {
            if u.truth(u.send(
                u.class("survarium.item.ItemFactory")?,
                "isSame",
                &[u.get(wp1, "dictId")?, u.get(wp2, "dictId")?],
            )?) {
                u.send(v_ammo_share, "setShared", &[Flag(true)])?;
            }
        } else {
            u.send(v_ammo_share, "setShared", &[Flag(false)])?;
        }
        u.send(v_ammo_share, "setSlots", &[u.get(this, "_slotsN")?])?;
        u.send(
            v_ammo_share,
            "setData",
            &[
                u.get(this, "_compassionItems")?,
                u.get(this, "_slotItems")?,
                Flag(true),
                u.get(this, "_softUpdate")?,
            ],
        )?;
        u.send(v_ammo_share, "setProfileId", &[u.get(pp, "profileId")?])?;
        Ok(Undefined)
    }

    fn _update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "parent")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_activeIndex",
            u.get(
                u.cast(
                    u.get(this, "parent")?,
                    u.class("survarium.interfaces.ILocalPaperDoll")?,
                ),
                "selectedIndex",
            )?,
        )?;
        u.send(
            this,
            "removeEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "_update")?],
        )?;
        if (!(u.truth(u.get(this, "_targetAmmo")?))) || (!(u.truth(u.get(this, "_pdData")?))) {
            return Ok(Undefined);
        }

        let pp = u.cast(
            u.path(this, &["parent", "parent"])?,
            u.class("survarium.interfaces.ILocalPlayerProfile")?,
        );
        _ = u.cast(
            u.send(pp, "get_ammo_share", &[])?,
            u.class("survarium.ammo.AmmoShareLite")?,
        );

        u.send(this, "showShareComponent", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CHANGE")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn find_aviable_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let inv = args.first().copied().unwrap_or(Null);

        let mut is_quickslot: Value;
        let mut main_data: Value;
        let mut can_be_placed: Value;
        let mut slot_target: Value;
        let mut h: Value;
        let mut count: Value;
        let v_icon: Value;
        let mut clips: Value;
        let item_data: Value;
        let mut j: Value;
        let mut ammo_data: Value;
        if !(u.truth(u.get(this, "_pdData")?)) {
            return Ok(Undefined);
        }
        let nm = Number(f64::from(u.int(u.path(this, &["_targetAmmo", "length"])?)));
        let mut i = Number(0.0);
        while u.compare(i, nm, Comparison::Less) {
            u.iteration()?;
            is_quickslot = Flag(u.equals(
                u.path(
                    u.at(u.get(this, "_targetAmmo")?, i)?,
                    &["ammo_slots", "length"],
                )?,
                Number(0.0),
            ));
            if (u.truth(u.get(
                u.at(
                    u.get(this, "_pdData")?,
                    u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "weapon_slot")?,
                )?,
                "dictId",
            )?)) || (u.truth(is_quickslot))
            {
                main_data = u.at(
                    u.get(this, "_pdData")?,
                    u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "weapon_slot")?,
                )?;
                if !(u.truth(is_quickslot)) {
                    u.set(this, "_targetId", u.get(main_data, "dictId")?)?;
                    can_be_placed = Flag(u.truth(u.send(
                        u.class("survarium.item.ItemFactory")?,
                        "getPair",
                        &[u.get(inv, "dictId")?, u.get(this, "_targetId")?],
                    )?));
                } else {
                    u.set(
                        this,
                        "_targetId",
                        u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "weapon_slot")?,
                    )?;
                    can_be_placed = Flag(u.truth(u.send(
                        u.class("survarium.player.LocalPaperDoll")?,
                        "getSlotPair",
                        &[u.get(inv, "category")?, u.get(this, "_targetId")?],
                    )?));
                }
                if u.truth(can_be_placed) {
                    slot_target = Number(0.0);
                    h = Number(0.0);
                    while u.compare(
                        h,
                        u.path(this, &["_compassionItems", "length"])?,
                        Comparison::Less,
                    ) {
                        u.iteration()?;
                        if u.equals(
                            u.get(u.at(u.get(this, "_compassionItems")?, h)?, "dictId")?,
                            u.get(inv, "dictId")?,
                        ) {
                            if ((u.equals(
                                u.get(u.at(u.get(this, "_compassionItems")?, h)?, "canBuy")?,
                                Flag(false),
                            )) && (u.equals(u.get(inv, "canBuy")?, Flag(true))))
                                || (u
                                    .get(u.at(u.get(this, "_compassionItems")?, h)?, "canBuy")?
                                    .missing())
                            {
                                u.set(
                                    u.at(u.get(this, "_compassionItems")?, h)?,
                                    "canBuy",
                                    u.get(inv, "canBuy")?,
                                )?;
                            }
                            return Ok(Undefined);
                        }
                        h = Number(f64::from(u.int(Number((u.number(h)) + 1.0))));
                    }
                    count = Number(f64::from(u.int(u.get(inv, "value")?)));
                    if u.truth(is_quickslot) {
                        if ((u.truth(main_data)) && (!u.equals(u.get(inv, "itemId")?, Number(0.0))))
                            && (u.equals(u.get(inv, "itemId")?, u.get(main_data, "itemId")?))
                        {
                            slot_target = Number(f64::from(u.int(
                                u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "weapon_slot")?,
                            )));
                            count = Number(f64::from(u.int(u.get(main_data, "value")?)));
                        } else if u.equals(i, Number((u.number(nm)) - (1.0))) {
                            slot_target = Number(0.0);
                        } else {
                            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                            continue;
                        }
                    } else {
                        j = Number(0.0);
                        while u.compare(
                            j,
                            u.path(
                                u.at(u.get(this, "_targetAmmo")?, i)?,
                                &["ammo_slots", "length"],
                            )?,
                            Comparison::Less,
                        ) {
                            u.iteration()?;
                            ammo_data = u.at(
                                u.get(this, "_pdData")?,
                                u.at(
                                    u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "ammo_slots")?,
                                    j,
                                )?,
                            )?;
                            if ((u.truth(ammo_data))
                                && (!u.equals(u.get(inv, "itemId")?, Number(0.0))))
                                && (u.equals(u.get(inv, "itemId")?, u.get(ammo_data, "itemId")?))
                            {
                                slot_target = Number(f64::from(u.int(u.at(
                                    u.get(u.at(u.get(this, "_targetAmmo")?, i)?, "ammo_slots")?,
                                    j,
                                )?)));
                                count = Number(f64::from(u.int(u.get(ammo_data, "value")?)));
                                break;
                            } else {
                                count = Number(0.0);
                            }
                            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                        }
                    }
                    if (!(u.truth(is_quickslot))) && (u.truth(u.get(inv, "value")?)) {
                        if u.equals(i, Number(0.0)) {
                            u.set(
                                this,
                                "_totalAmmo1",
                                u.plus(u.get(this, "_totalAmmo1")?, u.get(inv, "value")?),
                            )?;
                        } else {
                            u.set(
                                this,
                                "_totalAmmo2",
                                u.plus(u.get(this, "_totalAmmo2")?, u.get(inv, "value")?),
                            )?;
                        }
                    }
                    if u.equals(u.get(inv, "clipSize")?, Number(0.0)) {
                        u.set(inv, "clipSize", Number(1.0))?;
                    }
                    if u.truth(u.get(inv, "icon")?) {
                        v_icon = u.send(
                            u.cast(u.get(inv, "icon")?, u.class("survarium.core.Icon")?),
                            "clone",
                            &[],
                        )?;
                    } else {
                        v_icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
                    }
                    clips = Number(1.0);
                    if u.truth(u.get(inv, "clipsInBag")?) {
                        clips = Number(u.number(u.get(inv, "clipsInBag")?));
                    } else if u.truth(u.get(inv, "quickSlotItemSize")?) {
                        clips = Number(u.number(u.send(
                            u.class("survarium.controls.PlayerInfo")?,
                            "pocketUnits",
                            &[u.get(inv, "category")?, u.get(inv, "quickSlotItemSize")?],
                        )?));
                    }
                    item_data = u.construct(u.class("survarium.data.ItemData")?, &[])?;
                    u.set(item_data, "name", u.get(inv, "name")?)?;
                    u.set(item_data, "dictId", u.get(inv, "dictId")?)?;
                    u.set(item_data, "category", u.get(inv, "category")?)?;
                    u.set(item_data, "itemId", u.get(inv, "itemId")?)?;
                    u.set(item_data, "isStack", u.get(inv, "isStack")?)?;
                    u.set(item_data, "value", u.get(inv, "value")?)?;
                    u.set(item_data, "itemDescription", u.get(inv, "itemDescription")?)?;
                    u.set(item_data, "properties", u.get(inv, "properties")?)?;
                    u.set(item_data, "clipSize", u.get(inv, "clipSize")?)?;
                    u.set(item_data, "weight", u.get(inv, "weight")?)?;
                    u.set(item_data, "cost", u.get(inv, "cost")?)?;
                    u.set(item_data, "lockText", u.get(inv, "lockText")?)?;
                    u.set(
                        item_data,
                        "unlockLevelLabel",
                        u.get(inv, "unlockLevelLabel")?,
                    )?;
                    u.set(item_data, "canBuy", u.get(inv, "canBuy")?)?;
                    u.set(item_data, "itemLevel", u.get(inv, "itemLevel")?)?;
                    u.set(item_data, "clipsInBag", clips)?;
                    u.set(item_data, "slotId", slot_target)?;
                    u.set(item_data, "slotTarget", slot_target)?;
                    u.set(item_data, "count", count)?;
                    u.set(item_data, "icon", v_icon)?;
                    u.set(item_data, "dragIcon", v_icon)?;
                    u.set(
                        item_data,
                        "weaponTarget",
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[u.plus(i, Number(1.0)), Number(3.0)],
                        )?,
                    )?;
                    u.send(u.get(this, "_compassionItems")?, "push", &[item_data])?;
                    return Ok(Undefined);
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_targetAmmo", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_targetSlots", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_targetId", Number(-1.0))?;
        u.set(
            this,
            "_compassionItems",
            u.construct(u.class("Array")?, &[])?,
        )?;
        u.set(this, "_totalAmmo1", Number(0.0))?;
        u.set(this, "_totalAmmo2", Number(0.0))?;
        u.set(this, "_activeIndex", Number(-1.0))?;
        u.set(this, "_slotItems", u.construct(u.class("Array")?, &[])?)?;
        u.base_init(this, "Sprite", &[])?;
        Ok(Undefined)
    }
}

pub mod ammo_share_element {
    use super::*;
    pub const AMMO_SHARE_ELEMENT: Panel = Panel {
        name: "survarium.ammo.AmmoShareElement",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("SHOW_CARD", Kind::String),
            Field("HIDE_CARD", Kind::String),
        ],
        instance: &[
            Field("id", Kind::Int),
            Field("index", Kind::Uint),
            Field("arrayIndex", Kind::Uint),
            Field("itemLevel", Kind::Uint),
            Field("pair", Kind::Uint),
            Field("group", Kind::Uint),
            Field("updated", Kind::Boolean),
            Field("available", Kind::Uint),
            Field("ammoHintArea", Kind::Reference),
            Field("weaponSlot", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("stepper_backpack", Kind::Reference),
            Field("backpack_label", Kind::Reference),
            Field("background_tx", Kind::Reference),
            Field("lock", Kind::Reference),
            Field("textFieldLock", Kind::Reference),
            Field("textFieldLock2", Kind::Reference),
            Field("textFieldEquipped", Kind::Reference),
            Field("lock_mc", Kind::Reference),
            Field("hintButton", Kind::Reference),
            Field("_ignoreChange", Kind::Boolean),
            Field("_maxWeight", Kind::Number),
            Field("_max", Kind::Int),
            Field("_data", Kind::Reference),
            Field("_cardItem", Kind::Reference),
            Field("_owner", Kind::Reference),
            Field("_topTarget", Kind::Reference),
            Field("_clipSize", Kind::Int),
            Field("_clipsInBag", Kind::Number),
            Write("x", set_x),
            Write("owner", set_owner),
            Read("width", get_width),
            Read("height", get_height),
            Write("height", set_height),
            Method("setData", set_data),
            Method("styledChar", styled_char),
            Method("ignoreChange", ignore_change),
            Method("getData", get_data),
            Method("update", update),
            Method("disable", disable),
            Method("clear", clear),
            Method("getWeight", get_weight),
            Method("getCount", get_count),
            Method("setCount", set_count),
            Method("selectNewAmmo", select_new_ammo),
            Read("cardItem", get_card_item),
            Method("onCardOver", on_card_over),
            Method("onCardOut", on_card_out),
            Method("configUI", config_ui),
            Method("stepperChange", stepper_change),
            Method("onElementSlider", on_element_slider),
            Method("updateText", update_text),
            Method("clips", clips),
            Method("updateSteppers", update_steppers),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "x",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_owner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_owner", value)?;
        Ok(Undefined)
    }

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(274.0))
    }

    fn get_height(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(144.0))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "height", value)?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = args.first().copied().unwrap_or(Null);
        let apply_count = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        u.send(this, "gotoAndStop", &[Number(2.0)])?;
        u.set(u.get(this, "textFieldEquipped")?, "visible", Flag(true))?;
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(this, "mouseEnabled", Flag(true))?;
        u.set(
            u.get(this, "backpack_label")?,
            "visible",
            u.set(u.get(this, "slider")?, "visible", Flag(true))?,
        )?;
        u.set(u.get(this, "weaponSlot")?, "visible", Flag(true))?;
        let copy = u.construct(u.class("survarium.data.ItemData")?, &[])?;
        u.set(copy, "name", u.get(item, "name")?)?;
        u.set(copy, "dictId", u.get(item, "dictId")?)?;
        u.set(copy, "category", u.get(item, "category")?)?;
        u.set(copy, "itemId", u.get(item, "itemId")?)?;
        u.set(copy, "slotId", u.get(item, "slotId")?)?;
        u.set(copy, "icon", u.send(u.get(item, "icon")?, "clone", &[])?)?;
        u.set(
            copy,
            "dragIcon",
            u.send(u.get(item, "icon")?, "clone", &[])?,
        )?;
        u.set(copy, "isStack", u.get(item, "isStack")?)?;
        u.set(copy, "value", u.get(item, "value")?)?;
        u.set(copy, "count", u.get(item, "count")?)?;
        u.set(copy, "properties", u.get(item, "properties")?)?;
        u.set(copy, "clipSize", u.get(item, "clipSize")?)?;
        u.set(copy, "weight", u.get(item, "weight")?)?;
        u.set(copy, "slotTarget", u.get(item, "slotTarget")?)?;
        u.set(copy, "weaponTarget", u.get(item, "weaponTarget")?)?;
        u.set(copy, "clipsInBag", u.get(item, "clipsInBag")?)?;
        u.set(copy, "canBuy", u.get(item, "canBuy")?)?;
        u.set(copy, "unlockLevelLabel", u.get(item, "unlockLevelLabel")?)?;
        u.set(copy, "itemLevel", u.get(item, "itemLevel")?)?;
        u.set(this, "itemLevel", u.get(item, "itemLevel")?)?;
        u.set(this, "_data", copy)?;
        u.set(this, "_cardItem", item)?;
        let unlocked = Flag(
            !(u.truth({
                let test = Flag(u.equals(u.get(item, "canBuy")?, Flag(false)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.path(this, &["_data", "value"])?, Number(0.0)))
                }
            })),
        );
        u.set(this, "_clipSize", u.get(copy, "clipSize")?)?;
        u.set(this, "_clipsInBag", u.get(copy, "clipsInBag")?)?;
        u.set(u.get(this, "textField")?, "text", u.get(copy, "name")?)?;
        u.set(u.get(this, "textField")?, "textColor", Number(13162969.0))?;
        u.set(u.get(this, "slider")?, "shiftInterval", Number(-3.0))?;
        u.set(u.get(this, "slider")?, "renderer", u.text("ItemRoundCell"))?;
        u.set(u.get(this, "slider")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "slider")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "weaponSlot")?,
            "content",
            u.path(this, &["_data", "icon"])?,
        )?;
        u.send(
            u.get(this, "slider")?,
            "removeEventListener",
            &[u.text("valueChange"), u.get(this, "onElementSlider")?],
        )?;
        u.set(
            this,
            "_max",
            Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    (u.number(u.get(this, "available")?)) * (u.number(u.get(this, "_clipsInBag")?)),
                )))) * (u.number(u.get(this, "_clipSize")?)),
            )))),
        )?;
        u.set(this, "focusable", Flag(true))?;
        u.set(this, "_ignoreChange", Flag(true))?;
        u.set(u.get(this, "stepper_backpack")?, "minimum", Number(0.0))?;
        u.set(
            u.get(this, "stepper_backpack")?,
            "maximum",
            u.get(this, "_max")?,
        )?;
        u.set(
            u.get(this, "stepper_backpack")?,
            "stepSize",
            u.get(this, "_clipSize")?,
        )?;
        u.send(u.get(this, "stepper_backpack")?, "invalidateData", &[])?;
        u.set(u.get(this, "stepper_backpack")?, "enabled", unlocked)?;
        u.set(u.get(this, "stepper_backpack")?, "focusable", unlocked)?;
        u.set(u.get(this, "stepper_backpack")?, "mouseEnabled", unlocked)?;
        u.set(u.get(this, "stepper_backpack")?, "mouseChildren", unlocked)?;
        u.set(u.get(this, "slider")?, "enabled", unlocked)?;
        u.set(u.get(this, "slider")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "slider")?, "maximum", u.get(this, "_max")?)?;
        u.set(u.get(this, "slider")?, "total", u.get(this, "_max")?)?;
        u.set(u.get(this, "slider")?, "maxSize", u.get(this, "available")?)?;
        u.set(
            u.get(this, "slider")?,
            "snapInterval",
            u.get(this, "_clipSize")?,
        )?;
        if u.truth(apply_count) {
            u.set(
                u.get(this, "slider")?,
                "value",
                u.path(this, &["_data", "count"])?,
            )?;
        }
        u.send(this, "updateText", &[])?;
        u.send(this, "updateSteppers", &[])?;
        u.set(this, "_ignoreChange", Flag(false))?;
        u.set(u.get(this, "textField")?, "x", Number(123.0))?;
        u.set(
            u.get(this, "lock_mc")?,
            "y",
            u.plus(u.path(this, &["slider", "y"])?, Number(4.0)),
        )?;
        u.set(
            u.get(this, "lock_mc")?,
            "x",
            u.plus(u.path(this, &["slider", "x"])?, Number(3.0)),
        )?;
        u.set(
            u.get(this, "lock_mc")?,
            "visible",
            Flag(!(u.truth(unlocked))),
        )?;
        if !(u.truth(unlocked)) {
            if u.truth(u.path(this, &["_data", "unlockLevelLabel"])?) {
                u.set(
                    u.get(this, "textFieldLock2")?,
                    "text",
                    u.path(this, &["_data", "unlockLevelLabel"])?,
                )?;
                u.set(u.get(this, "lock")?, "visible", Flag(true))?;
                if u.truth(u.get(this, "hintButton")?) {
                    u.set(
                        u.get(this, "hintButton")?,
                        "visible",
                        u.path(this, &["lock", "visible"])?,
                    )?;
                    u.set(
                        u.get(this, "hintButton")?,
                        "tipData",
                        u.record(&[(
                            "name",
                            u.add(&[
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.get(item, "lockText")?],
                                )?,
                                u.text(" \""),
                                u.send(
                                    this,
                                    "styledChar",
                                    &[u.get(item, "unlockLevelLabel")?, u.text("yellow")],
                                )?,
                                u.text("\""),
                            ]),
                        )]),
                    )?;
                }
            }
            u.set(
                u.get(this, "textFieldLock2")?,
                "y",
                Number((u.number(u.path(this, &["lock_mc", "y"])?)) - (5.0)),
            )?;
            u.set(
                u.get(this, "textFieldLock2")?,
                "x",
                u.plus(u.path(this, &["lock_mc", "x"])?, Number(12.0)),
            )?;
            if u.truth(u.get(this, "hintButton")?) {
                u.set(
                    u.get(this, "hintButton")?,
                    "y",
                    Number((u.number(u.path(this, &["lock_mc", "x"])?)) - (4.0)),
                )?;
                u.set(
                    u.get(this, "hintButton")?,
                    "y",
                    Number((u.number(u.path(this, &["lock_mc", "y"])?)) - (3.0)),
                )?;
            }
        } else {
            if u.truth(u.get(this, "hintButton")?) {
                u.set(u.get(this, "hintButton")?, "visible", Flag(false))?;
            }
            u.set(u.get(this, "textFieldLock")?, "text", u.text(""))?;
            u.set(u.get(this, "textFieldLock2")?, "text", u.text(""))?;
            u.set(u.get(this, "lock")?, "visible", Flag(false))?;
        }
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onElementSlider")?],
        )?;
        Ok(Undefined)
    }

    fn styled_char(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let content = u.coerce(Value::arg(args, 0), Kind::String);
        let style = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(u.coerce(
            u.add(&[
                u.text("<"),
                style,
                u.text(">"),
                content,
                u.text("</"),
                style,
                u.text(">"),
            ]),
            Kind::String,
        ))
    }

    fn ignore_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ignoreChange", Flag(true))?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = args.first().copied().unwrap_or(Null);
        let force = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        let prev_value = Number(f64::from(u.int(u.path(this, &["slider", "value"])?)));
        u.send(this, "setData", &[item])?;
        u.set(this, "_ignoreChange", Flag(true))?;
        if (!u.equals(u.path(this, &["slider", "value"])?, prev_value))
            && ((u.truth(force))
                || (u.compare(prev_value, u.get(item, "count")?, Comparison::LessEqual)))
        {
            u.set(u.get(this, "slider")?, "value", prev_value)?;
        }
        u.set(this, "_ignoreChange", Flag(false))?;
        Ok(Undefined)
    }

    fn disable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_data", Null)?;
        u.set(this, "_cardItem", Null)?;
        u.set(this, "focusable", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "mouseEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "updated", Flag(false))?;
        u.set(this, "_topTarget", Null)?;
        Ok(Undefined)
    }

    fn get_weight(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Number(0.0));
        }
        Ok(Number(
            ((u.number(u.path(this, &["_data", "weight"])?))
                * (u.number(u.path(this, &["slider", "value"])?)))
                / (u.number(u.path(this, &["slider", "snapInterval"])?)),
        ))
    }

    fn get_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Number(0.0));
        }
        let count = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                ((u.number(u.path(this, &["slider", "value"])?))
                    / (u.number(u.get(this, "_clipSize")?)))
                    / (u.number(u.get(this, "_clipsInBag")?)),
            )],
        )?) as u32));
        Ok(Number(f64::from(u.int(count) as u32)))
    }

    fn set_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let used_slots = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let clamp = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));

        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        let free_weight = Number(
            (f64::from(u.int(Number(
                ((u.number(u.get(this, "available")?)) - (u.number(used_slots)))
                    * (u.number(u.get(this, "_clipsInBag")?)),
            )))) * (u.number(u.path(this, &["_data", "weight"])?)),
        );
        let capacity = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(
                    (f64::from(u.int(Number(
                        (u.number(free_weight)) / (u.number(u.path(this, &["_data", "weight"])?)),
                    )))) * (u.number(u.get(this, "_clipSize")?)),
                ),
                Number(0.0),
            ],
        )?)));
        let new_total = Number(f64::from(u.int(u.send(this, "clips", &[capacity])?)));
        if !u.equals(u.path(this, &["slider", "total"])?, new_total) {
            u.set(u.get(this, "slider")?, "total", new_total)?;
        }
        if u.truth(clamp)
            && u.compare(
                u.path(this, &["slider", "total"])?,
                u.path(this, &["slider", "value"])?,
                Comparison::Less,
            )
        {
            u.set(
                u.get(this, "slider")?,
                "value",
                u.path(this, &["slider", "total"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn select_new_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let ammo_share = u.cast(
            u.get(this, "_owner")?,
            u.class("survarium.ammo.AmmoShareLite")?,
        );
        if !(u.truth(u.get(event, "itemData")?)) {
            u.send(this, "disable", &[])?;
            u.set(this, "updated", Flag(true))?;
            u.send(ammo_share, "reflow", &[this])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "slider")?,
            "removeEventListener",
            &[u.text("valueChange"), u.get(this, "onElementSlider")?],
        )?;
        u.set(this, "updated", Flag(true))?;
        if u.truth(u.get(event, "itemData")?) {
            u.send(
                this,
                "setData",
                &[
                    u.cast(
                        u.get(event, "itemData")?,
                        u.class("survarium.data.ItemData")?,
                    ),
                    Flag(true),
                ],
            )?;
        }
        u.send(this, "updateText", &[])?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onElementSlider")?],
        )?;
        u.send(ammo_share, "reflow", &[this])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn get_card_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_cardItem")
    }

    fn on_card_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_cardItem")?.missing() {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[
                        u.get(u.class("survarium.ammo.AmmoShareElement")?, "SHOW_CARD")?,
                        Flag(true),
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn on_card_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[
                    u.get(u.class("survarium.ammo.AmmoShareElement")?, "HIDE_CARD")?,
                    Flag(true),
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "hintButton")?) {
            u.set(
                u.get(this, "hintButton")?,
                "tooltipRendererName",
                u.text("SrvProfileTipRendererStyled"),
            )?;
        }
        u.send(
            u.get(this, "ammoHintArea")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onCardOver")?,
            ],
        )?;
        u.send(
            u.get(this, "ammoHintArea")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onCardOut")?,
            ],
        )?;
        u.set(u.get(this, "stepper_backpack")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "stepper_backpack")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "stepperChange")?],
        )?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "updateText")?],
        )?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onElementSlider")?],
        )?;
        u.set(
            u.get(this, "backpack_label")?,
            "visible",
            Flag(!u.get(this, "_data")?.missing()),
        )?;
        if u.truth(u.get(this, "background_tx")?) {
            u.set(
                u.get(this, "background_tx")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ammo_label")],
                )?,
            )?;
        }
        u.set(
            u.get(this, "textFieldEquipped")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("ammo_equipped_label")],
            )?,
        )?;
        u.set(
            u.get(this, "lock")?,
            "mouseEnabled",
            u.set(
                u.get(this, "textFieldLock2")?,
                "mouseEnabled",
                u.set(u.get(this, "textFieldLock")?, "mouseEnabled", Flag(false))?,
            )?,
        )?;
        Ok(Undefined)
    }

    fn stepper_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(
            u.get(this, "slider")?,
            "value",
            u.path(event, &["target", "value"])?,
        )?;
        Ok(Undefined)
    }

    fn on_element_slider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ammo_share: Value;
        if !(u.truth(u.get(this, "focusable")?)) {
            return Ok(Undefined);
        }
        if u.is(
            u.get(this, "_owner")?,
            u.class("survarium.ammo.AmmoShareLite")?,
        ) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("ammo_count_updated"),
                    Number(f64::from(u.int(u.path(this, &["slider", "value"])?) as u32)),
                    Number(f64::from(u.int(u.path(this, &["slider", "total"])?) as u32)),
                ],
            )?;
            ammo_share = u.cast(
                u.get(this, "_owner")?,
                u.class("survarium.ammo.AmmoShareLite")?,
            );
            u.send(ammo_share, "reflow", &[this])?;
            if u.truth(u.get(this, "_ignoreChange")?) {
                return Ok(Undefined);
            }
            u.set(this, "updated", Flag(true))?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        u.send(this, "updateSteppers", &[])?;
        Ok(Undefined)
    }

    fn clips(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let amount = Number(u.number(Value::arg(args, 0)));
        Ok(Number(f64::from(u.int(Number(
            (f64::from(u.int(Number(
                (u.number(amount)) / (u.number(u.get(this, "_clipSize")?)),
            )))) * (u.number(u.get(this, "_clipSize")?)),
        )))))
    }

    fn update_steppers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "stepper_backpack")?,
            "value",
            u.path(this, &["slider", "value"])?,
        )?;
        u.set(
            u.get(this, "backpack_label")?,
            "text",
            u.string(u.path(this, &["slider", "value"])?),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SHOW_CARD", u.text("ammoShowCard"))?;
        u.set(this, "HIDE_CARD", u.text("ammoHideCard"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "itemLevel", Number(999.0))?;
        u.set(this, "_maxWeight", Number(0.0))?;
        u.set(this, "_clipsInBag", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(
            this,
            "removeChild",
            &[u.send(this, "getChildByName", &[u.text("stepper_storage")])?],
        )?;
        u.send(
            this,
            "removeChild",
            &[u.send(this, "getChildByName", &[u.text("textFieldStorage")])?],
        )?;
        u.set(u.get(this, "textFieldEquipped")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "backpack_label")?,
            "visible",
            u.set(u.get(this, "slider")?, "visible", Flag(false))?,
        )?;
        u.set(u.get(this, "stepper_backpack")?, "visible", Flag(false))?;
        u.set(u.get(this, "lock_mc")?, "visible", Flag(false))?;
        u.set(u.get(this, "weaponSlot")?, "visible", Flag(false))?;
        u.send(this, "gotoAndStop", &[Number(1.0)])?;
        Ok(Undefined)
    }
}

pub mod ammo_share_lite {
    use super::*;
    pub const AMMO_SHARE_LITE: Panel = Panel {
        name: "survarium.ammo.AmmoShareLite",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["survarium.interfaces.IAmmoShare"],
        shared: &[
            Field("GROUP_AMMO", Kind::Uint),
            Field("GROUP_ITEMS", Kind::Uint),
            Field("PAIR_AMMO1", Kind::Uint),
            Field("PAIR_AMMO2", Kind::Uint),
            Field("PAIR_ITEMS", Kind::Uint),
            Field("_id", Kind::Reference),
            Field("_itemCard", Kind::Any),
            Method("getInstance", get_instance),
            Method("setItemCard", set_item_card),
        ],
        instance: &[
            Field("tx_weigth", Kind::Reference),
            Field("activeIndex", Kind::Int),
            Field("aviableWeight", Kind::Number),
            Field("_softUpdate", Kind::Boolean),
            Field("_slotsN", Kind::Int),
            Field("_ammo_indexes", Kind::Reference),
            Field("_ammoList", Kind::Reference),
            Field("_profileID", Kind::Uint),
            Field("_data", Kind::Reference),
            Field("_dataSlots", Kind::Reference),
            Field("_isShared", Kind::Boolean),
            Field("_relocateArray", Kind::Reference),
            Field("_isReflow", Kind::Boolean),
            Field("_tempAmmoLst", Kind::Reference),
            Field("_elemetns", Kind::Reference),
            Field("_elemetnsSlots", Kind::Reference),
            Field("_ammoBags", Kind::Uint),
            Field("_pocketSize", Kind::Uint),
            Field("_targetElement", Kind::Reference),
            Field("_items_container", Kind::Reference),
            Field("_btn_yes", Kind::Reference),
            Field("_btn_cancel", Kind::Reference),
            Field("_unsetted_slot", Kind::Int),
            Field("_emptyElements", Kind::Reference),
            Field("_renderer", Kind::Reference),
            Method("registerWeightTextField", register_weight_text_field),
            Method("registerRenderer", register_renderer),
            Method("getEmptyElement", get_empty_element),
            Write("acceptButton", set_accept_button),
            Write("cancelButton", set_cancel_button),
            Write("ammoBags", set_ammo_bags),
            Write("pocketSize", set_pocket_size),
            Method("getItemsList", get_items_list),
            Method("getAmmoRenderer", get_ammo_renderer),
            Method(
                "highlightAmmoRendererSlider",
                highlight_ammo_renderer_slider,
            ),
            Method("highlightAmmoRendererCell", highlight_ammo_renderer_cell),
            Method("swapElements", swap_elements),
            Method("updateElement", update_element),
            Method("acceptItemCard", accept_item_card),
            Method("closePopup", close_popup),
            Method("setProfileId", set_profile_id),
            Method("setSlots", set_slots),
            Method("setShared", set_shared),
            Method("getShared", get_shared),
            Method("reflow", reflow),
            Method("getSlotData", get_slot_data),
            Method("getAmmoList", get_ammo_list),
            Method("setAmmo", set_ammo),
            Method("reflowElements", reflow_elements),
            Method("setData", set_data),
            Field("_shown", Kind::Boolean),
            Field("_waiting", Kind::Boolean),
            Write("shown", set_shown),
            Method("fresh", fresh),
            Method("checkApplyButton", check_apply_button),
            Method("getCount", get_count),
            Method("config", config),
            Method("draw", draw),
            Method("onChange", on_change),
            Method("onControlChanges", on_control_changes),
            Method("clear", clear),
            Method("trace_relocate", trace_relocate),
            Method("prepare_new_data", prepare_new_data),
            Method("cancel", cancel),
            Method("clearElements", clear_elements),
            Method("relocateItem", relocate_item),
            Method("relocateAmmo", relocate_ammo),
            Method("clearData", clear_data),
            Method("updateData", update_data),
            Method("_setData", _set_data),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_instance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_id")?)) {
            u.construct(u.class("survarium.ammo.AmmoShareLite")?, &[])?;
        }
        u.get(this, "_id")
    }

    fn set_item_card(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_card = Value::arg(args, 0);
        u.set(this, "_itemCard", item_card)?;
        u.send(
            u.get(this, "_itemCard")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "COMPLETE")?,
                u.get(u.send(this, "getInstance", &[])?, "acceptItemCard")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn register_weight_text_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight_field = Value::arg(args, 0);
        u.set(this, "tx_weigth", weight_field)?;
        Ok(Undefined)
    }

    fn register_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer_class = Value::arg(args, 0);

        let mut element: Value;
        u.set(this, "_renderer", renderer_class)?;
        let mut i = Number(0.0);

        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            element = u.construct(u.get(this, "_renderer")?, &[])?;
            u.send(u.get(this, "_emptyElements")?, "push", &[element])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_empty_element(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_emptyElements", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            element = u.at(u.get(this, "_emptyElements")?, i)?;
            if !(u.truth(u.get(element, "parent")?)) {
                return Ok(element);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Null)
    }

    fn set_accept_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_btn_yes", value)?;
        u.set(u.get(this, "_btn_yes")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "_btn_yes")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "setAmmo")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_cancel_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_btn_cancel", value)?;
        u.set(u.get(this, "_btn_cancel")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "_btn_cancel")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "cancel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_ammo_bags(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_ammoBags", value)?;
        Ok(Undefined)
    }

    fn set_pocket_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_pocketSize", value)?;
        Ok(Undefined)
    }

    fn get_items_list(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn get_ammo_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let element_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(this, "fresh", &[])?;
        if u.truth(u.get(this, "_elemetns")?) {
            if u.truth(u.at(u.get(this, "_elemetns")?, element_index)?) {
                u.set(
                    u.at(u.get(this, "_elemetns")?, element_index)?,
                    "arrayIndex",
                    element_index,
                )?;
            }
            return u.at(u.get(this, "_elemetns")?, element_index);
        }
        Ok(Null)
    }

    fn highlight_ammo_renderer_slider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let element_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(this, "fresh", &[])?;
        if u.truth(u.get(this, "_elemetns")?) {
            if u.truth(u.at(u.get(this, "_elemetns")?, element_index)?) {
                u.set(
                    u.at(u.get(this, "_elemetns")?, element_index)?,
                    "arrayIndex",
                    element_index,
                )?;
            }
            return u.get(u.at(u.get(this, "_elemetns")?, element_index)?, "slider");
        }
        Ok(Null)
    }

    fn highlight_ammo_renderer_cell(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let element_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let hover = Flag(u.truth(Value::arg(args, 1)));
        u.send(this, "fresh", &[])?;
        if u.truth(u.get(this, "_elemetns")?)
            && u.truth(u.at(u.get(this, "_elemetns")?, element_index)?)
        {
            u.send(
                u.get(u.at(u.get(this, "_elemetns")?, element_index)?, "slider")?,
                "hoverCells",
                &[hover],
            )?;
        }
        Ok(Undefined)
    }

    fn swap_elements(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from_slot = Number(f64::from(u.int(Value::arg(args, 0))));
        let to_slot = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut from_element = Null;
        let mut to_element = Null;

        let mut slot_element: Value;
        let moved: Value;
        u.send(this, "fresh", &[])?;
        let count = Number(f64::from(
            u.int(u.path(this, &["_elemetnsSlots", "length"])?) as u32,
        ));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            slot_element = u.at(u.get(this, "_elemetnsSlots")?, i)?;
            if u.equals(u.get(slot_element, "index")?, from_slot) {
                from_element = slot_element;
            }
            if u.equals(u.get(slot_element, "index")?, to_slot) {
                to_element = slot_element;
            }
            if (u.truth(from_element)) && (u.truth(to_element)) {
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if (u.truth(from_element)) && (u.truth(to_element)) {
            moved = u.get(from_element, "data")?;
            u.set(from_element, "data", u.get(to_element, "data")?)?;
            if u.truth(u.get(from_element, "data")?) {
                u.set(u.get(from_element, "data")?, "slotId", from_slot)?;
            }
            u.set(to_element, "data", moved)?;
            if u.truth(moved) {
                u.set(moved, "slotId", to_slot)?;
            }
        }
        u.send(this, "setAmmo", &[])?;
        Ok(Undefined)
    }

    fn update_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let move_ = Value::arg(args, 0);
        let new_item = args.get(1).copied().unwrap_or(Null);

        let mut slot_element: Value;
        u.send(this, "fresh", &[])?;
        let mut item = Null;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_dataSlots", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_dataSlots")?, i)?, "dictId")?,
                u.get(move_, "dict_id")?,
            ) {
                if (!(u.truth(item)))
                    || (u.equals(
                        u.get(u.at(u.get(this, "_dataSlots")?, i)?, "slotId")?,
                        u.get(move_, "targetSlot")?,
                    ))
                {
                    item = u.at(u.get(this, "_dataSlots")?, i)?;
                }
                if u.equals(u.get(item, "slotId")?, u.get(move_, "targetSlot")?) {
                    break;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if !(u.truth(item)) {
            if u.truth(new_item) {
                item = new_item;
            } else {
                return Ok(Undefined);
            }
        } else if (u.truth(new_item))
            && (u.truth(u.send(
                u.class("survarium.constants.ProfileSlot")?,
                "isPocket",
                &[u.get(move_, "targetSlot")?],
            )?))
        {
            u.set(item, "count", u.get(new_item, "count")?)?;
            u.set(item, "value", u.get(new_item, "value")?)?;
        } else if u.truth(new_item) {
            {
                let target_obj = item;
                u.set(
                    target_obj,
                    "count",
                    u.plus(u.get(target_obj, "count")?, u.get(new_item, "value")?),
                )?
            };
        }
        let mut j = Number(0.0);

        while u.compare(
            j,
            u.path(this, &["_elemetnsSlots", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot_element = u.at(u.get(this, "_elemetnsSlots")?, j)?;
            if u.equals(u.get(slot_element, "index")?, u.get(move_, "targetSlot")?) {
                u.set(item, "descriptor", u.get(move_, "sourceSlot")?)?;
                u.set(slot_element, "data", item)?;
                u.send(this, "setAmmo", &[])?;
                break;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn accept_item_card(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_relocateArray", u.construct(u.class("Array")?, &[])?)?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("apply_profile_items"),
                u.get(this, "_relocateArray")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn close_popup(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "fresh", &[])?;
        u.send(this, "prepare_new_data", &[])?;
        Ok(Undefined)
    }

    fn set_profile_id(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let profile_id = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_profileID", profile_id)?;
        Ok(Undefined)
    }

    fn set_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot_count = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))),
        ));
        u.set(this, "_slotsN", slot_count)?;
        Ok(Undefined)
    }

    fn set_shared(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shared = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_isShared", shared)?;
        Ok(Undefined)
    }

    fn get_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_isShared")?)))
    }

    fn reflow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);
        let mut other_count: Value;

        let mut element: Value;
        let mut other: Value;

        let mut j: Value;
        u.send(this, "fresh", &[])?;
        if u.truth(u.get(this, "_isReflow")?) {
            return Ok(Undefined);
        }
        u.set(this, "_isReflow", Flag(true))?;

        let mut all_empty = Flag(true);
        let count = Number(f64::from(
            u.int(u.path(this, &["_elemetns", "length"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            if (!u.equals(
                u.get(element, "group")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "GROUP_ITEMS")?,
            )) && ((!(u.truth(source)))
                || ((u.equals(u.get(element, "pair")?, u.get(source, "pair")?))
                    && (!u.equals(u.get(element, "index")?, u.get(source, "index")?))))
            {
                other_count = Number(0.0);
                j = Number(0.0);

                while u.compare(j, count, Comparison::Less) {
                    u.iteration()?;
                    other = u.at(u.get(this, "_elemetns")?, j)?;
                    if (!u.equals(u.get(other, "index")?, u.get(element, "index")?))
                        && (u.equals(u.get(element, "group")?, u.get(other, "group")?))
                    {
                        other_count =
                            Number(u.number(u.plus(other_count, u.send(other, "getCount", &[])?)));
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
                u.send(element, "setCount", &[other_count, Flag(true)])?;
                if (u.truth(all_empty))
                    && (!u.equals(u.send(element, "getCount", &[])?, Number(0.0)))
                {
                    all_empty = Flag(false);
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);
        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            if u.equals(
                u.get(element, "group")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "GROUP_ITEMS")?,
            ) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if (u.truth(source)) && (!u.equals(u.get(element, "pair")?, u.get(source, "pair")?)) {
                other_count = Number(0.0);
                j = Number(0.0);

                while u.compare(j, count, Comparison::Less) {
                    u.iteration()?;
                    other = u.at(u.get(this, "_elemetns")?, j)?;
                    if (!u.equals(u.get(other, "index")?, u.get(element, "index")?))
                        && (u.equals(u.get(element, "group")?, u.get(other, "group")?))
                    {
                        other_count =
                            Number(u.number(u.plus(other_count, u.send(other, "getCount", &[])?)));
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
                if u.truth(all_empty) {
                    u.send(element, "setCount", &[other_count, Flag(true)])?;
                } else {
                    u.send(element, "setCount", &[other_count, Flag(false)])?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "_isReflow", Flag(false))?;
        Ok(Undefined)
    }

    fn get_slot_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut i: Value;
        u.send(this, "fresh", &[])?;
        if u.truth(u.get(this, "_ammoList")?) {
            i = Number(0.0);

            while u.compare(i, u.path(this, &["_ammoList", "length"])?, Comparison::Less) {
                u.iteration()?;
                if (u.truth(u.at(u.get(this, "_ammoList")?, i)?))
                    && (u.equals(u.get(u.at(u.get(this, "_ammoList")?, i)?, "slot")?, slot))
                {
                    return u.at(u.get(this, "_ammoList")?, i);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Null)
    }

    fn get_ammo_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));
        let exclude_used = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let except_slot = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(-1.0))),
        ));

        let mut skip: Value;
        let mut j: Value;
        let mut element: Value;
        let mut element_data: Value;
        u.send(this, "fresh", &[])?;
        u.set(u.get(this, "_tempAmmoLst")?, "length", Number(0.0))?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_ammoList", "length"])?, Comparison::Less) {
            u.iteration()?;
            skip = Flag(false);
            if !u.equals(
                u.get(u.at(u.get(this, "_ammoList")?, i)?, "weaponTarget")?,
                weapon,
            ) {
                skip = Flag(true);
            } else {
                u.set(u.at(u.get(this, "_ammoList")?, i)?, "enabled", Flag(true))?;
                if (u.equals(except_slot, Number(-1.0)))
                    || (!u.equals(
                        u.get(u.at(u.get(this, "_ammoList")?, i)?, "slotId")?,
                        except_slot,
                    ))
                {
                    j = Number(0.0);

                    while u.compare(j, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
                        u.iteration()?;
                        element = u.at(u.get(this, "_elemetns")?, j)?;
                        element_data = u.send(element, "getData", &[])?;
                        if u.truth(element_data)
                            && u.equals(
                                u.get(u.at(u.get(this, "_ammoList")?, i)?, "dictId")?,
                                u.get(element_data, "dictId")?,
                            )
                        {
                            if u.truth(exclude_used) {
                                skip = Flag(true);
                                break;
                            } else {
                                u.set(u.at(u.get(this, "_ammoList")?, i)?, "enabled", Flag(false))?;
                            }
                        }
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    }
                }
            }
            if !(u.truth(skip)) {
                u.send(
                    u.get(this, "_tempAmmoLst")?,
                    "push",
                    &[u.at(u.get(this, "_ammoList")?, i)?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.get(this, "_tempAmmoLst")
    }

    fn set_ammo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;
        u.send(this, "fresh", &[])?;
        u.set(this, "_relocateArray", u.construct(u.class("Array")?, &[])?)?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            u.set(element, "updated", Flag(false))?;
            u.send(this, "relocateAmmo", &[element])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_elemetnsSlots", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "relocateItem",
                &[u.get(u.at(u.get(this, "_elemetnsSlots")?, i)?, "data")?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("apply_profile_items"),
                u.get(this, "_relocateArray")?,
            ],
        )?;
        u.send(this, "clear", &[])?;
        u.set(
            u.get(this, "_btn_yes")?,
            "enabled",
            u.set(u.get(this, "_btn_cancel")?, "enabled", Flag(false))?,
        )?;
        Ok(Undefined)
    }

    fn reflow_elements(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;

        u.send(this, "fresh", &[])?;
        u.set(this, "activeIndex", Number(4.0))?;
        let step_y = Number(f64::from(u.int(u.plus(Number(144.0), Number(5.0)))));
        let step_x = Number(f64::from(u.int(u.plus(Number(275.0), Number(5.0)))));
        let mut shift_y = Number(0.0);
        let mut shift_x = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            if !(u.truth(element)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            if (u.equals(
                u.get(element, "pair")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO1")?,
            )) || (u.equals(
                u.get(element, "pair")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO2")?,
            )) {
                if (((u.equals(u.get(this, "activeIndex")?, Number(0.0)))
                    && (u.equals(
                        u.get(element, "pair")?,
                        u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO1")?,
                    )))
                    || ((u.equals(u.get(this, "activeIndex")?, Number(1.0)))
                        && (u.equals(
                            u.get(element, "pair")?,
                            u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO2")?,
                        ))))
                    || (u.equals(u.get(this, "activeIndex")?, Number(4.0)))
                {
                    if !(u.truth(u.get(element, "parent")?)) {
                        u.set(element, "y", shift_y)?;
                        u.send(u.get(this, "_items_container")?, "addContent", &[element])?;
                    }
                } else if u.truth(u.get(element, "parent")?) {
                    u.send(
                        u.get(this, "_items_container")?,
                        "removeContent",
                        &[element],
                    )?;
                }
            } else if u.equals(u.get(this, "activeIndex")?, Number(-1.0)) {
                u.set(element, "y", shift_y)?;
                u.send(u.get(this, "_items_container")?, "addContent", &[element])?;
            } else {
                u.send(
                    u.get(this, "_items_container")?,
                    "removeContent",
                    &[element],
                )?;
            }
            if !(u.truth(u.get(element, "parent")?)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            u.set(element, "y", shift_y)?;
            u.set(element, "x", shift_x)?;
            shift_y = Number(f64::from(u.int(u.plus(shift_y, step_y))));
            if u.equals(
                Number((u.number(shift_y)) / (u.number(step_y))),
                Number(3.0),
            ) {
                shift_y = Number(0.0);
                shift_x = Number(f64::from(u.int(u.plus(shift_x, step_x))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ammo_list = Value::arg(args, 0);
        let slot_items = Value::arg(args, 1);
        let soft_update = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        u.set(this, "_data", ammo_list)?;
        u.set(this, "_dataSlots", slot_items)?;
        u.set(
            this,
            "_softUpdate",
            if u.truth(u.get(this, "_waiting")?) {
                {
                    let test = u.get(this, "_softUpdate")?;
                    if !u.truth(test) { test } else { soft_update }
                }
            } else {
                soft_update
            },
        )?;
        u.set(this, "_ammoList", u.get(this, "_data")?)?;
        if u.truth(u.get(this, "_shown")?) {
            u.send(this, "invalidateData", &[])?;
        } else {
            u.set(this, "_waiting", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn set_shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_shown", value)?;
        if u.truth(value) {
            u.send(this, "fresh", &[])?;
        }
        Ok(Undefined)
    }

    fn fresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_waiting")?) {
            u.set(this, "_waiting", Flag(false))?;
            u.send(this, "invalidateData", &[])?;
            u.send(this, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn check_apply_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_btn_yes")?,
            "enabled",
            u.set(u.get(this, "_btn_cancel")?, "enabled", Flag(true))?,
        )?;
        Ok(Undefined)
    }

    fn get_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let exclude = Value::arg(args, 0);

        let mut element: Value;
        let mut count = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            if !(u.truth(element)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.equals(
                u.get(element, "group")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "GROUP_ITEMS")?,
            ) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if !u.equals(u.get(element, "index")?, u.get(exclude, "index")?) {
                count = Number(u.number(u.plus(count, u.send(element, "getCount", &[])?)));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(u.number(count)))
    }

    fn config(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "config")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onChange")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onChange")?],
        )?;
        u.set(
            u.get(this, "_items_container")?,
            "name",
            u.text("items_container"),
        )?;
        u.set(
            u.get(this, "_items_container")?,
            "elemntShift",
            Number(15.0),
        )?;
        u.send(this, "addChild", &[u.get(this, "_items_container")?])?;
        u.set(u.get(this, "_items_container")?, "width", Number(575.0))?;
        u.set(u.get(this, "_items_container")?, "height", Number(500.0))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) && u.truth(u.get(this, "_data")?)
        {
            u.send(this, "_setData", &[u.get(this, "_data")?])?;
        }
        Ok(Undefined)
    }

    fn on_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;
        let mut weight: Value;
        let mut slot_item: Value;
        let mut total_weight = Number(0.0);
        let count = Number(f64::from(u.int(u.path(this, &["_elemetns", "length"])?)));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;

            if u.truth(u.send(element, "getData", &[])?) {
                weight = Number(u.number(u.send(element, "getWeight", &[])?));
                total_weight = Number(u.number(u.plus(total_weight, weight)));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        _ = Number(f64::from(
            u.int(u.path(this, &["_elemetnsSlots", "length"])?),
        ));
        i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_elemetnsSlots", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot_item = u.get(u.at(u.get(this, "_elemetnsSlots")?, i)?, "data")?;
            if u.truth(slot_item) {
                weight = Number(
                    (u.number(u.get(slot_item, "value")?))
                        * (u.number(u.get(slot_item, "weight")?)),
                );
                total_weight = Number(u.number(u.plus(total_weight, weight)));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }

        Ok(Undefined)
    }

    fn on_control_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "checkApplyButton", &[])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn trace_relocate(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let relocations = Value::arg(args, 0);

        let mut i = Number(0.0);

        while u.compare(i, u.get(relocations, "length")?, Comparison::Less) {
            u.iteration()?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn prepare_new_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            u.send(element, "disable", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "clear", &[])?;
        Ok(Undefined)
    }

    fn cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "fresh", &[])?;
        u.send(this, "prepare_new_data", &[])?;
        u.send(this, "_setData", &[u.get(this, "_ammoList")?])?;
        u.set(
            u.get(this, "_btn_cancel")?,
            "enabled",
            u.set(u.get(this, "_btn_yes")?, "enabled", Flag(false))?,
        )?;
        Ok(Undefined)
    }

    fn clear_elements(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_elemetns", "length"])?, Comparison::Less) {
            u.iteration()?;
            element = u.at(u.get(this, "_elemetns")?, i)?;
            u.send(element, "disable", &[])?;
            u.send(
                u.get(this, "_items_container")?,
                "removeContent",
                &[element],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(u.get(this, "_elemetns")?, "length", Number(0.0))?;
        Ok(Undefined)
    }

    fn relocate_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let item_id: Value;
        let profile_id: Value;
        let dict_id: Value;
        let target_slot_id: Value;
        let source_slot_id: Value;
        let inventory_count: Value;
        let move_count: Value;
        let move_: Value;
        let slot_item = item;
        if u.truth(slot_item) {
            item_id = Number(f64::from(u.int(
                if (u.equals(u.get(slot_item, "itemId")?, Number(-1.0)))
                    || (u.truth(u.send(
                        u.class("survarium.data.Guesses")?,
                        "guessedId",
                        &[u.get(slot_item, "itemId")?],
                    )?))
                {
                    Number(0.0)
                } else {
                    u.get(slot_item, "itemId")?
                },
            ) as u32));
            profile_id = Number(f64::from(u.int(u.get(this, "_profileID")?) as u32));
            dict_id = Number(f64::from(u.int(u.get(slot_item, "dictId")?) as u32));
            target_slot_id = Number(f64::from(u.int(u.get(slot_item, "slotId")?) as u32));
            source_slot_id = Number(f64::from(u.int(
                if !u.equals(u.get(slot_item, "descriptor")?, Number(0.0)) {
                    u.get(slot_item, "descriptor")?
                } else {
                    Number(100.0)
                },
            ) as u32));
            inventory_count = Number(f64::from(u.int(u.get(slot_item, "count")?) as u32));
            move_count = Number(f64::from(u.int(u.get(slot_item, "value")?) as u32));
            if u.truth(inventory_count) {
                move_ = u.send(
                    u.class("survarium.data.Relocation")?,
                    "move",
                    &[
                        profile_id,
                        item_id,
                        dict_id,
                        source_slot_id,
                        target_slot_id,
                        move_count,
                    ],
                )?;
                u.set(move_, "count_in_inventory", inventory_count)?;
                u.send(u.get(this, "_relocateArray")?, "push", &[move_])?;
            }
        }
        Ok(Undefined)
    }

    fn relocate_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let element = Value::arg(args, 0);

        let item_id: Value;
        let profile_id: Value;
        let dict_id: Value;
        let target_slot_id: Value;
        let source_slot_id: Value;
        let move_count: Value;
        let move_: Value;
        let ammo = u.send(element, "getData", &[])?;
        if u.truth(ammo) {
            item_id = Number(f64::from(u.int(
                if (u.equals(u.get(ammo, "itemId")?, Number(-1.0)))
                    || (u.truth(u.send(
                        u.class("survarium.data.Guesses")?,
                        "guessedId",
                        &[Number(f64::from(u.int(u.get(ammo, "itemId")?) as u32))],
                    )?))
                {
                    Number(0.0)
                } else {
                    u.get(ammo, "itemId")?
                },
            ) as u32));
            profile_id = Number(f64::from(u.int(u.get(this, "_profileID")?) as u32));
            dict_id = Number(f64::from(u.int(u.get(ammo, "dictId")?) as u32));
            target_slot_id = Number(f64::from(u.int(u.get(element, "index")?) as u32));
            source_slot_id = Number(f64::from(u.int(if !u.get(ammo, "source_slot")?.missing() {
                u.get(ammo, "source_slot")?
            } else {
                Number(100.0)
            }) as u32));
            move_count = Number(f64::from(
                u.int(u.path(element, &["slider", "position"])?) as u32
            ));
            move_ = u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    profile_id,
                    item_id,
                    dict_id,
                    source_slot_id,
                    target_slot_id,
                    move_count,
                ],
            )?;
            u.set(move_, "count_in_inventory", move_count)?;
            u.send(u.get(this, "_relocateArray")?, "push", &[move_])?;
        }
        Ok(Undefined)
    }

    fn clear_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "clearData")?,
            ],
        )?;
        u.send(this, "prepare_new_data", &[])?;
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "updateData")?,
            ],
        )?;
        u.send(this, "_setData", &[u.get(this, "_data")?])?;
        Ok(Undefined)
    }

    fn _set_data_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let slot_index = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut entry: Value;
        let mut slot_pos = Number(0.0);

        while u.compare(slot_pos, u.get(outer, "ln")?, Comparison::Less) {
            u.iteration()?;
            entry = u.at(u.path(outer, &["$this", "_elemetns"])?, slot_pos)?;
            if (!u.equals(
                u.get(entry, "pair")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
            )) && (u.equals(slot_index, u.get(entry, "index")?))
            {
                return Ok(Flag(true));
            }
            slot_pos = Number(f64::from(u.int(Number((u.number(slot_pos)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn _set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("ln", Number(0.0))]);
        let value = Value::arg(args, 0);

        let mut v_element = Null;

        let mut ln2: Value;

        let mut get_index_owned: Value;
        let mut v_element_slot: Value;

        let mut j: Value;
        let mut list: Value;

        let mut item_data: Value;
        let mut k: Value;
        let mut el_data: Value;
        let mut index_iterator: Value;
        let mut new_index: Value;
        u.set(this, "_ammoList", value)?;
        if u.truth(u.get(value, "length")?) {
            u.send(
                value,
                "sortOn",
                &[
                    u.list(&[u.text("weapon_target"), u.text("slot")]),
                    u.get(u.class("Array")?, "NUMERIC")?,
                ],
            )?;
        }
        let v_ammo_slots = Number(f64::from(u.int(Number(6.0)) as u32));

        let mut current_index = Number(0.0);
        let mut st_index = Number(0.0);
        let v_slot_to_iterate = Number(f64::from(u.int(v_ammo_slots) as u32));
        u.set(scope, "ln", u.path(this, &["_elemetns", "length"])?)?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            u.set(v_element, "index", u.get(this, "_unsetted_slot")?)?;
            u.send(
                u.get(v_element, "slider")?,
                "removeEventListener",
                &[u.text("valueChange"), u.get(this, "onChange")?],
            )?;
            u.send(
                v_element,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onControlChanges")?,
                ],
            )?;
            if u.truth(u.get(v_element, "parent")?) {
                u.send(
                    u.get(this, "_items_container")?,
                    "removeContent",
                    &[v_element],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let v_start_elements = u.send(u.get(this, "_elemetns")?, "concat", &[])?;
        u.set(u.get(this, "_elemetns")?, "length", Number(0.0))?;
        let mut ammo1_slots = Number(0.0);
        let mut ammo2_slots = Number(0.0);
        u.set(scope, "ln", u.get(value, "length")?)?;
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            item_data = u.cast(u.at(value, i)?, u.class("survarium.data.ItemData")?);
            if !u.equals(
                u.get(item_data, "weaponTarget")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
            ) {
                v_element = Null;
                ln2 = Number(f64::from(u.int(u.get(v_start_elements, "length")?)));
                k = Number(0.0);
                while u.compare(k, ln2, Comparison::Less) {
                    u.iteration()?;
                    if !(u.truth(u.at(v_start_elements, k)?)) {
                        k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                        continue;
                    }
                    el_data = u.send(u.at(v_start_elements, k)?, "getData", &[])?;
                    if (u.truth(el_data))
                        && (u.equals(u.get(el_data, "dictId")?, u.get(item_data, "dictId")?))
                    {
                        v_element = u.at(v_start_elements, k)?;
                        u.send(v_start_elements, "splice", &[k, Number(1.0)])?;
                    }
                    k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                }
                if !(u.truth(v_element)) {
                    v_element = u.construct(u.get(this, "_renderer")?, &[])?;
                    u.set(v_element, "owner", this)?;
                }
                u.set(v_element, "index", u.get(item_data, "slotId")?)?;
                u.put(u.get(this, "_elemetns")?, current_index, v_element)?;
                current_index = Number(f64::from(u.int(u.plus(current_index, Number(1.0))) as u32));
                u.send(v_element, "ignoreChange", &[])?;
                u.set(
                    u.get(v_element, "slider")?,
                    "renderer",
                    u.text("ItemRoundCell"),
                )?;
                u.set(v_element, "available", u.get(this, "_ammoBags")?)?;
                u.set(
                    v_element,
                    "group",
                    u.get(u.class("survarium.ammo.AmmoShareLite")?, "GROUP_AMMO")?,
                )?;
                st_index = Number(f64::from(u.int(u.plus(st_index, Number(1.0))) as u32));
                u.set(v_element, "pair", u.get(item_data, "weaponTarget")?)?;
                if u.equals(
                    u.get(v_element, "pair")?,
                    u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO1")?,
                ) {
                    ammo1_slots = Number(f64::from(u.int(Number((u.number(ammo1_slots)) + 1.0))));
                } else {
                    ammo2_slots = Number(f64::from(u.int(Number((u.number(ammo2_slots)) + 1.0))));
                }
                if ((u.equals(u.get(this, "activeIndex")?, Number(0.0)))
                    || (u.equals(u.get(this, "activeIndex")?, Number(1.0))))
                    || (u.equals(u.get(this, "activeIndex")?, Number(4.0)))
                {
                    if !(u.truth(u.get(v_element, "parent")?)) {
                        u.send(u.get(this, "_items_container")?, "addContent", &[v_element])?;
                    }
                } else if u.truth(u.get(v_element, "parent")?) {
                    u.send(
                        u.get(this, "_items_container")?,
                        "removeContent",
                        &[v_element],
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(scope, "ln", u.path(this, &["_elemetns", "length"])?)?;
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            if (!u.equals(
                u.get(v_element, "pair")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
            )) && (u.equals(u.get(v_element, "index")?, u.get(this, "_unsetted_slot")?))
            {
                get_index_owned = u.bind(scope, _set_data_callback);
                index_iterator = Number(0.0);
                new_index = Number(f64::from(
                    u.int(u.at(u.get(this, "_ammo_indexes")?, Number(0.0))?) as u32,
                ));

                while u.truth(u.call(get_index_owned, &[new_index])?) {
                    u.iteration()?;
                    index_iterator =
                        Number(f64::from(u.int(Number((u.number(index_iterator)) + 1.0))));
                    new_index = Number(f64::from(
                        u.int(u.at(u.get(this, "_ammo_indexes")?, index_iterator)?) as u32,
                    ));
                }
                u.set(v_element, "index", new_index)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            scope,
            "ln",
            Number((u.number(u.path(this, &["_elemetns", "length"])?)) - (1.0)),
        )?;
        i = Number(f64::from(u.int(u.get(scope, "ln")?)));

        while u.compare(i, st_index, Comparison::Greater) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            if !u.equals(
                u.get(v_element, "pair")?,
                u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
            ) {
                if u.truth(u.get(v_element, "parent")?) {
                    u.send(
                        u.get(this, "_items_container")?,
                        "removeContent",
                        &[v_element],
                    )?;
                    u.send(v_element, "clear", &[])?;
                }
                u.send(u.get(this, "_elemetns")?, "splice", &[i, Number(1.0)])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.set(scope, "ln", u.get(v_start_elements, "length")?)?;
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(v_start_elements, i)?;
            if (u.truth(v_element))
                && (!u.equals(
                    u.get(v_element, "pair")?,
                    u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
                ))
            {
                if u.truth(u.get(v_element, "parent")?) {
                    u.send(
                        u.get(this, "_items_container")?,
                        "removeContent",
                        &[v_element],
                    )?;
                }
                u.send(v_start_elements, "splice", &[i, Number(1.0)])?;
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, v_slot_to_iterate, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "_elemetns")?, i)?)) {
                v_element = u.send(this, "getEmptyElement", &[])?;
                u.set(
                    v_element,
                    "group",
                    u.get(u.class("survarium.ammo.AmmoShareLite")?, "GROUP_AMMO")?,
                )?;
                u.set(v_element, "index", Number(999.0))?;
                if u.compare(ammo1_slots, Number(3.0), Comparison::Less) {
                    u.set(
                        v_element,
                        "pair",
                        u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO1")?,
                    )?;
                    ammo1_slots = Number(f64::from(u.int(Number((u.number(ammo1_slots)) + 1.0))));
                } else {
                    u.set(
                        v_element,
                        "pair",
                        u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_AMMO2")?,
                    )?;
                    ammo2_slots = Number(f64::from(u.int(Number((u.number(ammo2_slots)) + 1.0))));
                }
                if !(u.truth(u.get(v_element, "parent")?)) {
                    u.send(u.get(this, "_items_container")?, "addContent", &[v_element])?;
                }
                u.put(u.get(this, "_elemetns")?, current_index, v_element)?;
                current_index = Number(f64::from(u.int(u.plus(current_index, Number(1.0))) as u32));
                st_index = Number(f64::from(u.int(u.plus(st_index, Number(1.0))) as u32));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, u.get(this, "_slotsN")?, Comparison::Less) {
            u.iteration()?;
            v_element_slot = Null;
            u.set(scope, "ln", u.path(this, &["_elemetnsSlots", "length"])?)?;
            k = Number(0.0);

            while u.compare(k, u.get(scope, "ln")?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_elemetnsSlots")?, k)?, "index")?,
                    u.plus(i, Number(13.0)),
                ) {
                    v_element_slot = u.at(u.get(this, "_elemetnsSlots")?, k)?;
                    break;
                }
                k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
            }
            if !(u.truth(v_element_slot)) {
                v_element_slot = u.construct(u.class("Object")?, &[])?;
                u.send(u.get(this, "_elemetnsSlots")?, "push", &[v_element_slot])?;
            }
            u.set(v_element_slot, "index", u.plus(i, Number(13.0)))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            u.get(this, "_elemetnsSlots")?,
            "length",
            u.get(this, "_slotsN")?,
        )?;
        u.set(scope, "ln", u.path(this, &["_elemetns", "length"])?)?;
        st_index = Number(f64::from(u.int(u.plus(st_index, i)) as u32));
        i = Number(f64::from(u.int(u.get(scope, "ln")?)));

        while u.compare(i, st_index, Comparison::Greater) {
            u.iteration()?;
            v_element = u.send(u.get(this, "_elemetns")?, "pop", &[])?;
            u.send(
                v_element,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onControlChanges")?,
                ],
            )?;
            u.send(
                u.get(v_element, "slider")?,
                "removeEventListener",
                &[u.text("valueChange"), u.get(this, "onChange")?],
            )?;
            if u.truth(u.get(v_element, "parent")?) {
                u.send(
                    u.get(this, "_items_container")?,
                    "removeContent",
                    &[v_element],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.set(v_start_elements, "length", Number(0.0))?;
        k = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            if u.send(v_element, "getData", &[])?.missing() {
                u.send(
                    u.cast(
                        u.at(u.get(this, "_elemetns")?, k)?,
                        u.class("survarium.ammo.AmmoShareElement")?,
                    ),
                    "setData",
                    &[u.at(u.get(this, "_elemetns")?, k)?],
                )?;
            } else {
                u.send(v_element, "disable", &[])?;
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        if u.equals(u.get(this, "_ammoBags")?, u.get(this, "_slotsN")?) {
            _ = Number(f64::from(u.int(u.send(
                u.get(this, "_elemetns")?,
                "indexOf",
                &[v_element],
            )?) as u32));
        }
        u.send(
            u.get(this, "_elemetns")?,
            "sortOn",
            &[
                u.list(&[u.text("pair"), u.text("index")]),
                u.get(u.class("Array")?, "NUMERIC")?,
            ],
        )?;
        ln2 = Number(f64::from(u.int(u.get(value, "length")?)));
        i = Number(0.0);

        while u.compare(i, ln2, Comparison::Less) {
            u.iteration()?;
            item_data = u.at(value, i)?;
            j = Number(0.0);

            while u.compare(j, u.get(scope, "ln")?, Comparison::Less) {
                u.iteration()?;
                v_element = u.at(u.get(this, "_elemetns")?, j)?;
                if (u.truth(v_element))
                    && (((!u.equals(u.get(item_data, "slotId")?, Number(0.0)))
                        && (u.equals(u.get(item_data, "slotId")?, u.get(v_element, "index")?)))
                        || (((u.equals(u.get(item_data, "slotId")?, Number(0.0)))
                            && (u.truth(u.send(v_element, "getData", &[])?)))
                            && (u.equals(
                                u.get(item_data, "dictId")?,
                                u.get(u.send(v_element, "getData", &[])?, "dictId")?,
                            ))))
                {
                    if (((u.truth(u.get(this, "_softUpdate")?))
                        || (u.truth(u.get(v_element, "updated")?)))
                        && (u.truth(u.send(v_element, "getData", &[])?)))
                        && (u.equals(
                            u.get(item_data, "dictId")?,
                            u.get(u.send(v_element, "getData", &[])?, "dictId")?,
                        ))
                    {
                        u.set(v_element, "name", u.get(u.at(value, i)?, "name")?)?;
                        u.send(
                            v_element,
                            "update",
                            &[
                                u.at(value, i)?,
                                Flag(!(u.truth(u.get(this, "_softUpdate")?))),
                            ],
                        )?;
                        break;
                    } else {
                        u.set(v_element, "name", u.get(u.at(value, i)?, "name")?)?;
                        u.send(v_element, "setData", &[u.at(value, i)?, Flag(true)])?;
                        break;
                    }
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, u.get(this, "_slotsN")?, Comparison::Less) {
            u.iteration()?;
            v_element_slot = u.at(u.get(this, "_elemetnsSlots")?, i)?;
            u.set(v_element_slot, "data", Null)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let items_l = Number(f64::from(u.int(u.path(this, &["_dataSlots", "length"])?)));
        i = Number(0.0);

        while u.compare(i, items_l, Comparison::Less) {
            u.iteration()?;
            item_data = u.at(u.get(this, "_dataSlots")?, i)?;
            j = Number(0.0);

            while u.compare(j, u.get(this, "_slotsN")?, Comparison::Less) {
                u.iteration()?;
                v_element_slot = u.at(u.get(this, "_elemetnsSlots")?, j)?;
                if u.equals(u.get(v_element_slot, "index")?, u.get(item_data, "slotId")?) {
                    u.set(v_element_slot, "data", item_data)?;
                    break;
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            if ((!(u.truth(u.send(v_element, "getData", &[])?)))
                && (!u.equals(
                    u.get(v_element, "pair")?,
                    u.get(u.class("survarium.ammo.AmmoShareLite")?, "PAIR_ITEMS")?,
                )))
                && (!u.equals(u.get(v_element, "index")?, Number(999.0)))
            {
                list = u.send(
                    this,
                    "getAmmoList",
                    &[u.get(v_element, "pair")?, Flag(true)],
                )?;
                if (u.truth(u.get(list, "length")?)) && (u.truth(u.at(list, Number(0.0))?)) {
                    u.set(
                        v_element,
                        "name",
                        u.plus(u.text("[]"), u.get(u.at(list, Number(0.0))?, "name")?),
                    )?;
                    u.send(
                        v_element,
                        "setData",
                        &[u.at(list, Number(0.0))?, Flag(true)],
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            if !(u.truth(u.send(v_element, "getData", &[])?)) {
                u.send(v_element, "disable", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "reflow", &[Null])?;
        u.send(this, "onChange", &[Null])?;
        i = Number(0.0);

        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            u.send(
                u.get(v_element, "slider")?,
                "addEventListener",
                &[
                    u.text("valueChange"),
                    u.get(this, "onChange")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                v_element,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onControlChanges")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            u.get(this, "_elemetns")?,
            "sortOn",
            &[
                u.list(&[u.text("pair"), u.text("itemLevel"), u.text("index")]),
                u.get(u.class("Array")?, "NUMERIC")?,
            ],
        )?;
        let step_y = Number(f64::from(u.int(u.plus(Number(144.0), Number(5.0)))));
        let step_x = Number(f64::from(u.int(u.plus(Number(275.0), Number(5.0)))));
        let mut shift_y = Number(0.0);
        let mut shift_x = Number(0.0);
        i = Number(0.0);
        while u.compare(i, u.get(scope, "ln")?, Comparison::Less) {
            u.iteration()?;
            v_element = u.at(u.get(this, "_elemetns")?, i)?;
            if (!(u.truth(v_element))) || (!(u.truth(u.get(v_element, "parent")?))) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            u.set(v_element, "x", shift_x)?;
            u.set(v_element, "y", shift_y)?;
            shift_y = Number(f64::from(u.int(u.plus(shift_y, step_y))));
            if u.equals(
                Number((u.number(shift_y)) / (u.number(step_y))),
                Number(3.0),
            ) {
                shift_y = Number(0.0);
                shift_x = Number(f64::from(u.int(u.plus(shift_x, step_x))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GROUP_AMMO", Number(1.0))?;
        u.set(this, "GROUP_ITEMS", Number(2.0))?;
        u.set(this, "PAIR_AMMO1", Number(1.0))?;
        u.set(this, "PAIR_AMMO2", Number(2.0))?;
        u.set(this, "PAIR_ITEMS", Number(3.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "aviableWeight", Number(0.0))?;
        u.set(
            this,
            "_ammo_indexes",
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
        u.set(this, "_tempAmmoLst", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_elemetns", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_elemetnsSlots", u.construct(u.class("Array")?, &[])?)?;
        u.set(
            this,
            "_items_container",
            u.construct(u.class("survarium.controls.ScrollContent")?, &[])?,
        )?;
        u.set(this, "_emptyElements", u.construct(u.class("Array")?, &[])?)?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(u.class("survarium.ammo.AmmoShareLite")?, "_id", this)?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "config")?,
            ],
        )?;
        u.set(this, "name", u.text("AmmoShareLite instance"))?;
        Ok(Undefined)
    }
}

pub mod ammo_slider {
    use super::*;
    pub const AMMO_SLIDER: Panel = Panel {
        name: "survarium.ammo.AmmoSlider",
        base: "scaleform.clik.controls.Slider",
        interfaces: &[],
        shared: &[Field("NO_TINT", Kind::Reference)],
        instance: &[
            Field("trackMax", Kind::Reference),
            Field("trackCurrent", Kind::Reference),
            Field("trackMin", Kind::Reference),
            Field("trackSelect", Kind::Reference),
            Field("request_pos", Kind::Reference),
            Field("avi_pos", Kind::Reference),
            Field("shiftInterval", Kind::Int),
            Field("_trackWidth", Kind::Int),
            Field("_min_request", Kind::Int),
            Field("_maxSize", Kind::Uint),
            Field("_total", Kind::Int),
            Field("_selectValue", Kind::Uint),
            Field("_itemRenderer", Kind::Reference),
            Field("_cells", Kind::Reference),
            Field("_scaleRenderers", Kind::Boolean),
            Field("_hoverCells", Kind::Boolean),
            Field("openCells", Kind::Int),
            Field("blockedCells", Kind::Int),
            Field("blockedTint", Kind::Reference),
            Field("bonusCell", Kind::Int),
            Field("bonusTint", Kind::Reference),
            Field("bonusEmptyTint", Kind::Reference),
            Write("required", set_required),
            Read("required", get_required),
            Write("total", set_total),
            Read("total", get_total),
            Write("maxSize", set_max_size),
            Read("maxSize", get_max_size),
            Write("renderer", set_renderer),
            Write("value", set_value),
            Write("scaleRenders", set_scale_renders),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("handleInput", handle_input),
            Method("onMouseOver", on_mouse_over),
            Method("onMouseOut", on_mouse_out),
            Method("onMouseMove", on_mouse_move),
            Method("trackPress", track_press),
            Method("doDrag", do_drag),
            Method("updateThumb", update_thumb),
            Method("hoverCells", hover_cells),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_required(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.compare(value, u.get(this, "minimum")?, Comparison::Less) {
            value = Number(f64::from(u.int(u.get(this, "minimum")?)));
        } else if u.compare(value, u.get(this, "maximum")?, Comparison::Greater) {
            value = Number(f64::from(u.int(u.get(this, "maximum")?)));
        }
        u.set(this, "_min_request", value)?;
        Ok(Undefined)
    }

    fn get_required(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_min_request")?))))
    }

    fn set_total(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_total", value)?;
        u.send(this, "updateThumb", &[])?;
        Ok(Undefined)
    }

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_total")?))))
    }

    fn set_max_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_maxSize", value)?;
        Ok(Undefined)
    }

    fn get_max_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_maxSize")?) as u32)))
    }

    fn set_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if u.equals(value, u.text("")) {
            return Ok(Undefined);
        }
        let renderer_class = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
        if !renderer_class.missing() {
            u.set(this, "_itemRenderer", renderer_class)?;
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
        u.set(this, "_selectValue", u.get(this, "_value")?)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.SliderEvent")?,
                &[
                    u.text("valueChange"),
                    Flag(false),
                    Flag(true),
                    u.get(this, "_value")?,
                ],
            )?],
        )?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn set_scale_renders(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_scaleRenderers", value)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.plus(u.text("[ AmmoSlider: min:"), u.get(this, "minimum")?);
        Ok(u.coerce(
            u.add(&[
                u.text(" max:"),
                u.get(this, "maximum")?,
                u.text(" tot:"),
                u.get(this, "total")?,
                u.text(" val:"),
                u.get(this, "value")?,
                u.text(" sel:"),
                u.get(this, "_selectValue")?,
                u.text(" snap:"),
                u.get(this, "snapInterval")?,
                u.text(" mx:"),
                u.get(this, "_maxSize")?,
                u.text(" ]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                u.get(this, "onMouseOut")?,
            ],
        )?;
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "onMouseOver")?,
            ],
        )?;
        u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        u.base_send(this, "scaleform.clik.controls.Slider", "configUI", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                3
            } else {
                4
            };
            if choice == 0 {
                if (u.truth(key_press))
                    && (u.compare(
                        u.get(this, "value")?,
                        Number(
                            (u.number(u.get(this, "total")?))
                                * (u.number(u.get(this, "_snapInterval")?)),
                        ),
                        Comparison::Less,
                    ))
                {
                    u.set(
                        this,
                        "value",
                        u.plus(u.get(this, "value")?, u.get(this, "_snapInterval")?),
                    )?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.truth(key_press) {
                    u.set(
                        this,
                        "value",
                        Number(
                            (u.number(u.get(this, "value")?))
                                - (u.number(u.get(this, "_snapInterval")?)),
                        ),
                    )?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "minimum")?)?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "maximum")?)?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 4 {
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn on_mouse_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onMouseMove")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_mouse_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "track")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onMouseMove")?,
            ],
        )?;
        if !u.equals(u.get(this, "_selectValue")?, u.get(this, "value")?) {
            u.set(this, "_selectValue", u.get(this, "value")?)?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(1.0)],
            )?;
            u.send(this, "updateThumb", &[])?;
        }
        Ok(Undefined)
    }

    fn on_mouse_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let cursor_id: Value;
        let local_point = u.send(
            this,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(event, "stageX")?, u.get(event, "stageY")?],
            )?],
        )?;
        let pos_x = Number(
            (u.number(u.get(local_point, "x")?))
                - (u.number(if u.truth(u.get(this, "_dragOffset")?) {
                    u.path(this, &["_dragOffset", "x"])?
                } else {
                    Number(0.0)
                })),
        );
        let track_length = Number(
            ((u.number(u.get(this, "_trackWidth")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        let mut new_value = Number(u.number(u.plus(
            Number(
                (((u.number(pos_x)) - (u.number(u.get(this, "offsetLeft")?)))
                    / (u.number(track_length)))
                    * ((u.number(u.get(this, "_maximum")?)) - (u.number(u.get(this, "_minimum")?))),
            ),
            u.get(this, "_minimum")?,
        )));
        new_value = Number(u.number(u.send(this, "lockValue", &[new_value])?));
        if u.compare(new_value, u.get(this, "total")?, Comparison::Greater) {
            new_value = Number(u.number(u.get(this, "total")?));
        }
        if !u.equals(u.get(this, "_selectValue")?, new_value) {
            u.set(this, "_selectValue", new_value)?;
            cursor_id = Number(f64::from(u.int(
                if u.compare(
                    u.get(this, "_selectValue")?,
                    u.get(this, "_value")?,
                    Comparison::GreaterEqual,
                ) {
                    Number(10.0)
                } else {
                    Number(11.0)
                },
            ) as u32));
            u.set(
                u.get(this, "track")?,
                "data",
                u.record(&[(
                    "name",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[if u.equals(cursor_id, Number(10.0)) {
                            u.text("add")
                        } else {
                            u.text("remove")
                        }],
                    )?,
                )]),
            )?;
            u.send(u.get(this, "track")?, "invalidateData", &[])?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), cursor_id],
            )?;
            u.send(this, "updateThumb", &[])?;
        }
        Ok(Undefined)
    }

    fn track_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        u.set(this, "_trackPressed", Flag(true))?;
        u.set(u.get(this, "track")?, "focused", u.get(this, "_focused")?)?;
        let track_length = Number(
            ((u.number(u.get(this, "_trackWidth")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        let local_point = u.send(
            this,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(event, "stageX")?, u.get(event, "stageY")?],
            )?],
        )?;
        let pos_x = Number(
            (u.number(u.get(local_point, "x")?))
                - (u.number(if u.truth(u.get(this, "_dragOffset")?) {
                    u.path(this, &["_dragOffset", "x"])?
                } else {
                    Number(0.0)
                })),
        );
        let new_value = Number(u.number(u.send(
            this,
            "lockValue",
            &[u.plus(
                Number(
                    (((u.number(pos_x)) - (u.number(u.get(this, "offsetLeft")?)))
                        / (u.number(track_length)))
                        * ((u.number(u.get(this, "_maximum")?))
                            - (u.number(u.get(this, "_minimum")?))),
                ),
                u.get(this, "_minimum")?,
            )],
        )?));
        if (u.equals(u.get(this, "value")?, new_value))
            || (u.compare(new_value, u.get(this, "total")?, Comparison::Greater))
        {
            return Ok(Undefined);
        }
        u.set(this, "value", new_value)?;
        if !(u.truth(u.get(this, "liveDragging")?)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.SliderEvent")?,
                    &[
                        u.text("valueChange"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_value")?,
                    ],
                )?],
            )?;
        }
        u.set(this, "_trackDragMouseIndex", Number(0.0))?;
        u.set(this, "_dragOffset", u.record(&[("x", Number(0.0))]))?;
        Ok(Undefined)
    }

    fn do_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let local_point = u.send(
            this,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(event, "stageX")?, u.get(event, "stageY")?],
            )?],
        )?;
        let pos_x = Number(
            (u.number(u.get(local_point, "x")?))
                - (u.number(if u.truth(u.get(this, "_dragOffset")?) {
                    u.path(this, &["_dragOffset", "x"])?
                } else {
                    Number(0.0)
                })),
        );
        let track_length = Number(
            ((u.number(u.get(this, "_trackWidth")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        let mut new_value = Number(u.number(u.plus(
            Number(
                (((u.number(pos_x)) - (u.number(u.get(this, "offsetLeft")?)))
                    / (u.number(track_length)))
                    * ((u.number(u.get(this, "_maximum")?)) - (u.number(u.get(this, "_minimum")?))),
            ),
            u.get(this, "_minimum")?,
        )));
        let snapped_value = Number(u.number(u.send(this, "lockValue", &[new_value])?));
        if u.compare(new_value, snapped_value, Comparison::Greater) {
            _ = Number(u.number(u.plus(snapped_value, u.get(this, "_snapInterval")?)));
        } else {
            _ = Number((u.number(snapped_value)) - (u.number(u.get(this, "_snapInterval")?)));
        }
        new_value = Number(u.number(u.send(this, "lockValue", &[new_value])?));
        if u.equals(u.get(event, "target")?, u.get(this, "thumb")?) {
            if u.equals(u.get(this, "value")?, new_value) {
                return Ok(Undefined);
            }
            u.set(this, "value", new_value)?;
        }
        u.send(this, "updateThumb", &[])?;
        if u.truth(u.get(this, "liveDragging")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.SliderEvent")?,
                    &[
                        u.text("valueChange"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_value")?,
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_thumb(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut cell = Null;
        let mut cell_value: Value;
        let mut preview: Value;
        let mut blocked: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setChildIndex", &[u.get(this, "track")?, Number(0.0)])?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_cells", "length"])?, Comparison::Less) {
            u.iteration()?;
            cell = u.at(u.get(this, "_cells")?, i)?;
            cell_value = Number(f64::from(u.int(Number(
                (u.number(i)) * (u.number(u.get(this, "snapInterval")?)),
            )) as u32));
            preview = Flag(u.truth({
                let test = {
                    let test = {
                        let test = Flag(u.compare(
                            cell_value,
                            u.get(this, "_selectValue")?,
                            Comparison::GreaterEqual,
                        ));
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(cell_value, u.get(this, "value")?, Comparison::Less))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(this, "_selectValue")?,
                            u.get(this, "value")?,
                            Comparison::Less,
                        ))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    {
                        let test = {
                            let test = Flag(u.compare(
                                cell_value,
                                u.get(this, "value")?,
                                Comparison::GreaterEqual,
                            ));
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.compare(
                                    cell_value,
                                    u.get(this, "_selectValue")?,
                                    Comparison::Less,
                                ))
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(
                                u.get(this, "_selectValue")?,
                                u.get(this, "value")?,
                                Comparison::GreaterEqual,
                            ))
                        }
                    }
                }
            }));
            blocked = Flag(u.truth({
                let test = Flag(u.compare(i, u.get(this, "openCells")?, Comparison::Less));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        i,
                        Number(
                            (u.number(u.get(this, "openCells")?))
                                - (u.number(u.get(this, "blockedCells")?)),
                        ),
                        Comparison::GreaterEqual,
                    ))
                }
            }));
            if u.truth(preview) {
                u.set(
                    u.get(cell, "transform")?,
                    "colorTransform",
                    u.get(u.class("survarium.ammo.AmmoSlider")?, "NO_TINT")?,
                )?;
            } else if (u.equals(i, u.get(this, "bonusCell")?))
                && (!u.get(this, "bonusTint")?.missing())
            {
                u.set(
                    u.get(cell, "transform")?,
                    "colorTransform",
                    if u.compare(cell_value, u.get(this, "value")?, Comparison::Less) {
                        u.get(this, "bonusTint")?
                    } else {
                        u.get(this, "bonusEmptyTint")?
                    },
                )?;
            } else if (u.truth(blocked)) && (!u.get(this, "blockedTint")?.missing()) {
                u.set(
                    u.get(cell, "transform")?,
                    "colorTransform",
                    u.get(this, "blockedTint")?,
                )?;
            } else {
                u.set(
                    u.get(cell, "transform")?,
                    "colorTransform",
                    u.get(u.class("survarium.ammo.AmmoSlider")?, "NO_TINT")?,
                )?;
            }
            if (((u.compare(
                cell_value,
                u.get(this, "_selectValue")?,
                Comparison::GreaterEqual,
            )) && (u.compare(cell_value, u.get(this, "value")?, Comparison::Less)))
                && (u.compare(
                    u.get(this, "_selectValue")?,
                    u.get(this, "value")?,
                    Comparison::Less,
                )))
                || (((u.compare(cell_value, u.get(this, "value")?, Comparison::GreaterEqual))
                    && (u.compare(cell_value, u.get(this, "_selectValue")?, Comparison::Less)))
                    && (u.compare(
                        u.get(this, "_selectValue")?,
                        u.get(this, "value")?,
                        Comparison::GreaterEqual,
                    )))
            {
                u.send(cell, "gotoAndStop", &[Number(3.0)])?;
            } else if (u.compare(cell_value, u.get(this, "value")?, Comparison::Less))
                || (u.truth(blocked))
            {
                u.send(cell, "gotoAndStop", &[Number(4.0)])?;
            } else if u.compare(cell_value, u.get(this, "total")?, Comparison::Less) {
                u.send(cell, "gotoAndStop", &[Number(2.0)])?;
                if u.truth(u.get(this, "_hoverCells")?) {
                    u.send(cell, "gotoAndPlay", &[u.text("blink")])?;
                }
            } else {
                u.send(cell, "gotoAndStop", &[Number(1.0)])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.truth(cell) {
            u.set(u.get(this, "track")?, "height", u.get(cell, "height")?)?;
            u.set(
                u.get(this, "track")?,
                "width",
                Number(
                    ((u.number(u.get(this, "total")?)) / (u.number(u.get(this, "snapInterval")?)))
                        * (u.number(u.plus(u.get(cell, "width")?, u.get(this, "shiftInterval")?))),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn hover_cells(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hover = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_hoverCells", hover)?;
        u.send(this, "updateThumb", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let cell_count: Value;
        let mut j: Value;
        let mut cell = Null;
        let mut cell_width: Value;
        u.send(
            this,
            "gotoAndPlay",
            &[if !(u.truth(u.get(this, "enabled")?)) {
                u.text("disabled")
            } else {
                if u.truth(u.get(this, "_focused")?) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            }],
        )?;
        if u.truth(u.send(this, "isInvalid", &[u.text("settings")])?) {
            i = Number(0.0);

            while u.compare(i, u.path(this, &["_cells", "length"])?, Comparison::Less) {
                u.iteration()?;
                cell = u.at(u.get(this, "_cells")?, i)?;
                u.send(cell, "gotoAndStop", &[Number(1.0)])?;
                u.send(this, "removeChild", &[cell])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.set(u.get(this, "_cells")?, "length", Number(0.0))?;
            cell_count = Number(f64::from(u.int(Number(
                (u.number(u.get(this, "maximum")?)) / (u.number(u.get(this, "snapInterval")?)),
            )) as u32));
            j = Number(0.0);

            while u.compare(j, cell_count, Comparison::Less) {
                u.iteration()?;
                cell = u.construct(u.get(this, "_itemRenderer")?, &[])?;
                u.set(cell, "mouseEnabled", Flag(false))?;
                u.set(cell, "mouseChildren", Flag(false))?;
                u.put(u.get(this, "_cells")?, j, cell)?;
                u.send(cell, "gotoAndStop", &[Number(1.0)])?;
                if u.truth(u.get(this, "_scaleRenderers")?) {
                    cell_width = Number(f64::from(u.int(Number(
                        ((20.0) * (u.number(u.get(this, "_maxSize")?)))
                            / ((u.number(u.get(this, "maximum")?))
                                / (u.number(u.get(this, "snapInterval")?))),
                    )) as u32));
                    u.set(cell, "width", cell_width)?;
                } else {
                    cell_width = Number(f64::from(u.int(u.get(cell, "width")?) as u32));
                }
                u.set(
                    cell,
                    "x",
                    u.plus(
                        Number(2.0),
                        Number(
                            (u.number(j))
                                * (u.number(u.plus(cell_width, u.get(this, "shiftInterval")?))),
                        ),
                    ),
                )?;
                u.send(this, "addChild", &[cell])?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
            if u.truth(cell) {
                u.set(
                    this,
                    "_trackWidth",
                    Number(
                        (u.number(cell_count))
                            * (u.number(
                                u.plus(u.get(cell, "width")?, u.get(this, "shiftInterval")?),
                            )),
                    ),
                )?;
            }
        }
        u.send(this, "updateThumb", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "NO_TINT",
            u.construct(u.class("ColorTransform")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "shiftInterval", Number(4.0))?;
        u.set(this, "_cells", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "bonusCell", Number(-1.0))?;
        u.base_init(this, "scaleform.clik.controls.Slider", &[])?;
        u.set(
            this,
            "thumb",
            u.construct(u.class("scaleform.clik.controls.Button")?, &[])?,
        )?;
        if u.is(
            u.get(this, "track")?,
            u.class("scaleform.clik.controls.ToolTip")?,
        ) {
            u.set(u.get(this, "track")?, "mouseEnabled", Flag(true))?;
            u.set(
                u.cast(
                    u.get(this, "track")?,
                    u.class("scaleform.clik.controls.ToolTip")?,
                ),
                "tooltipRendererName",
                u.text("SrvTextHintRenderer"),
            )?;
        }
        Ok(Undefined)
    }
}
