use super::*;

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
            Method("isItemCraftable", is_item_craftable),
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
            Method("getFailModifiers", get_fail_modifiers),
            Method("fillModifiersNames", fill_modifiers_names),
            Method("getItemBroken", get_item_broken),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn set_items_compatibility(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_desc = Value::arg(args, 0);

        let mut v_v_object: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.get(v_desc, "length")?, Comparison::Less) {
            u.iteration()?;
            v_v_object = u.at(v_desc, i)?;
            if !(u.truth(u.at(
                u.get(this, "_itemsAgreements")?,
                u.get(v_v_object, "first_item_dict_id")?,
            )?)) {
                u.put(
                    u.get(this, "_itemsAgreements")?,
                    u.get(v_v_object, "first_item_dict_id")?,
                    u.construct(u.class("Array")?, &[])?,
                )?;
            }
            u.send(
                u.at(
                    u.get(this, "_itemsAgreements")?,
                    u.get(v_v_object, "first_item_dict_id")?,
                )?,
                "push",
                &[u.get(v_v_object, "second_item_dict_id")?],
            )?;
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
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut v_temp_list: Value;
        let l: Value;
        let mut str: Value;
        let mut i: Value;
        let v_list1 = u.construct(u.class("Array")?, &[])?;

        if !u.at(u.get(this, "_itemsAgreements")?, value)?.missing() {
            v_temp_list = u.at(u.get(this, "_itemsAgreements")?, value)?;
            l = Number(f64::from(u.int(u.get(v_temp_list, "length")?) as u32));
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.send(v_list1, "push", &[u.at(v_temp_list, i)?])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        {
            let iteration_values = u.get(this, "_itemsAgreements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                str = u.coerce(key_of, Kind::String);
                if !u.equals(str, u.send(value, "toString", &[])?) {
                    v_temp_list = u.at(u.get(this, "_itemsAgreements")?, str)?;
                    if !u.equals(u.send(v_temp_list, "indexOf", &[value])?, Number(-1.0)) {
                        u.send(v_list1, "push", &[Number(f64::from(u.int(str)))])?;
                    }
                }
            }
        }
        u.send(v_list1, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        Ok(v_list1)
    }

    fn get_pair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id1 = Number(f64::from(u.int(Value::arg(args, 0))));
        let dict_id2 = Number(f64::from(u.int(Value::arg(args, 1))));
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, dict_id1)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, dict_id1)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[dict_id2],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, dict_id2)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, dict_id2)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[dict_id1],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        Ok(Flag(false))
    }

    fn is_same(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_item1 = Number(f64::from(u.int(Value::arg(args, 0))));
        let v_item2 = Number(f64::from(u.int(Value::arg(args, 1))));

        let list1 = u.send(this, "getList", &[v_item1])?;
        let list2 = u.send(this, "getList", &[v_item2])?;
        if !u.equals(u.get(list1, "length")?, u.get(list2, "length")?) {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(list1, "length")?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(u.at(list1, i)?, u.at(list2, i)?) {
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
            return Ok(Number(f64::from(u.int(Number(3.0)))));
        }
        if ((((u.equals(current_item_category_id, Number(25.0)))
            || (u.equals(current_item_category_id, Number(26.0))))
            || (u.equals(current_item_category_id, Number(27.0))))
            || (u.equals(current_item_category_id, Number(28.0))))
            || (u.equals(current_item_category_id, Number(29.0)))
        {
            return Ok(Number(f64::from(u.int(Number(5.0)))));
        }
        Ok(Number(f64::from(u.int(Number(4.0)))))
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
                    Flag(!(u.truth(u.get(value, "repairTime")?)))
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
                        Flag(u.equals(u.get(value, "superCategory")?, Number(3.0)))
                    }
                }
            }
        })))
    }

    fn register_item_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let link = Value::arg(args, 0);
        u.set(this, "_itemDescriptor", link)?;
        Ok(Undefined)
    }

    fn get_inventory_item(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.construct(u.class("survarium.data.ItemData")?, &[])
    }

    fn create_base_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let icons: Value;

        let item_icon: Value;

        let ammo_items: Value;

        let ammo_l: Value;
        let mut j: Value;
        let mut descr_name: Value;
        let descr_data = u.send(
            u.get(this, "_itemDescriptor")?,
            "getItemDescription",
            &[dict_id],
        )?;
        let item_data = u.construct(u.class("survarium.data.ItemData")?, &[])?;
        let category = Number(f64::from(u.int(u.send(
            u.class("survarium.item.ItemFactory")?,
            "getCategory",
            &[u.get(descr_data, "category")?],
        )?)));
        if u.equals(category, Number(1.0)) {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("equipment")],
            )?;
        } else if u.equals(category, Number(2.0)) {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("weapons")],
            )?;
        } else if u.equals(category, Number(5.0)) {
            if ((u.equals(u.get(descr_data, "category")?, Number(27.0)))
                || (u.equals(u.get(descr_data, "category")?, Number(28.0))))
                || (u.equals(u.get(descr_data, "category")?, Number(29.0)))
            {
                icons = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("vouchers")],
                )?;
            } else if u.equals(u.get(descr_data, "category")?, Number(26.0)) {
                icons = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("decals")],
                )?;
            } else {
                icons = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("camo")],
                )?;
            }
        } else {
            icons = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("consumables")],
            )?;
        }
        if (u.get(descr_data, "icon_row")?.missing()) && (u.truth(icons)) {
            u.set(
                descr_data,
                "icon_row",
                u.plus(
                    Number(
                        (u.number(u.get(descr_data, "icon")?)) % (u.number(u.get(icons, "rows")?)),
                    ),
                    Number(1.0),
                ),
            )?;
            u.set(
                descr_data,
                "icon_column",
                u.plus(
                    Number(f64::from(u.int(Number(
                        (u.number(u.get(descr_data, "icon")?)) / (u.number(u.get(icons, "rows")?)),
                    )))),
                    Number(1.0),
                ),
            )?;
        }
        let icon_row = Number(f64::from(
            u.int(Number((u.number(u.get(descr_data, "icon_row")?)) - (1.0))),
        ));
        let icon_column = Number(f64::from(u.int(Number(
            (u.number(u.get(descr_data, "icon_column")?)) - (1.0),
        ))));
        if u.truth(icons) {
            u.set(
                item_data,
                "iconId",
                u.plus(
                    Number((u.number(icon_column)) * (u.number(u.get(icons, "rows")?))),
                    icon_row,
                ),
            )?;
            item_icon = u.send(icons, "getIcon", &[u.get(item_data, "iconId")?])?;
            u.set(item_data, "icon", item_icon)?;
            u.set(item_data, "dragIcon", u.send(item_icon, "clone", &[])?)?;
            u.set(item_data, "messIcon", u.send(item_icon, "clone", &[])?)?;
        } else {
            u.set(item_data, "iconId", Number(0.0))?;
            item_icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
            u.set(item_data, "icon", item_icon)?;
            u.set(item_data, "dragIcon", item_icon)?;
            u.set(item_data, "messIcon", item_icon)?;
        }
        if u.get(descr_data, "double_handed")?.missing() {
            u.set(descr_data, "double_handed", Flag(true))?;
        }
        u.set(
            item_data,
            "matchMakingLevel",
            u.get(descr_data, "match_making_level")?,
        )?;
        u.set(
            item_data,
            "additionalSlots",
            u.get(descr_data, "additional_slots")?,
        )?;
        u.set(item_data, "type", u.get(descr_data, "voucher_type")?)?;
        u.set(item_data, "superCategory", category)?;
        u.set(item_data, "category", u.get(descr_data, "category")?)?;
        u.set(item_data, "isWeapon", Flag(u.equals(category, Number(2.0))))?;
        u.set(item_data, "isStack", u.get(descr_data, "is_stack")?)?;
        u.set(
            item_data,
            "oneHanded",
            Flag(!(u.truth(u.get(descr_data, "double_handed")?))),
        )?;
        u.set(item_data, "isPremium", u.get(descr_data, "is_premium")?)?;
        u.set(item_data, "name", u.get(descr_data, "name")?)?;
        u.set(item_data, "dictId", dict_id)?;
        u.set(
            item_data,
            "repairCostRatio",
            u.get(descr_data, "repair_cost_ratio")?,
        )?;
        if u.get(descr_data, "modifiers")?.missing() {
            u.set(descr_data, "modifiers", u.list(&[]))?;
        }
        u.set(item_data, "modifiers", u.get(descr_data, "modifiers")?)?;
        u.set(
            item_data,
            "modifiersDefault",
            u.get(descr_data, "modifiers")?,
        )?;
        u.set(item_data, "rank", u.get(descr_data, "rarity_level")?)?;
        u.set(
            item_data,
            "fromBundle",
            Flag(u.compare(u.get(item_data, "rank")?, Number(0.0), Comparison::Greater)),
        )?;
        let def_modifers_count = Number(f64::from(
            u.int(u.path(item_data, &["modifiersDefault", "length"])?) as u32,
        ));
        let mut i = Number(0.0);
        while u.compare(i, def_modifers_count, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(item_data, "modifiersDefault")?, i)?,
                "isDefault",
                Flag(true),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(
            item_data,
            "properties",
            u.get(descr_data, "item_properties")?,
        )?;
        if u.truth(u.get(descr_data, "descr")?) {
            u.set(item_data, "itemDescription", u.get(descr_data, "descr")?)?;
        }
        u.set(item_data, "cost", u.get(descr_data, "cost")?)?;
        u.set(item_data, "itemLevel", u.get(descr_data, "level")?)?;
        if u.get(descr_data, "camo_available")?.missing() {
            u.set(descr_data, "camo_available", Number(1.0))?;
        }
        if u.get(descr_data, "decal_available")?.missing() {
            u.set(descr_data, "decal_available", Number(0.0))?;
        }
        u.set(item_data, "sellers", u.get(descr_data, "sellers")?)?;
        u.set(
            item_data,
            "camoAvailable",
            u.get(descr_data, "camo_available")?,
        )?;
        u.set(
            item_data,
            "decalAvailable",
            u.get(descr_data, "decal_available")?,
        )?;
        if u.get(descr_data, "upgrades_available")?.missing() {
            u.set(descr_data, "upgrades_available", Number(4.0))?;
        }
        u.set(
            item_data,
            "upgradesAvailable",
            u.get(descr_data, "upgrades_available")?,
        )?;
        u.set(item_data, "weight", u.get(descr_data, "weight")?)?;
        u.set(item_data, "clipSize", u.get(descr_data, "clip_size")?)?;
        u.set(
            item_data,
            "quickSlotItemSize",
            if u.truth(u.get(descr_data, "fills_whole_pocket")?) {
                Number(2.0)
            } else {
                Number(1.0)
            },
        )?;
        u.set(item_data, "clipsInBag", u.get(descr_data, "clips_in_bag")?)?;
        if !u.get(descr_data, "required_bags")?.missing() {
            u.set(
                item_data,
                "clipsInBag",
                Number((1.0) / (u.number(u.get(descr_data, "required_bags")?))),
            )?;
        }
        u.set(item_data, "usable", {
            let test = Flag(u.equals(u.get(item_data, "category")?, Number(27.0)));
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(u.get(item_data, "type")?, Number(3.0)));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(item_data, "type")?, Number(0.0)))
                    }
                }
            }
        })?;
        let mut str = u.text("");
        if u.truth(u.get(item_data, "isWeapon")?) {
            if !(u.truth(u.get(descr_data, "ammo_text")?)) {
                ammo_items = Null;
                if u.truth(ammo_items) {
                    _ = u.text("");
                    ammo_l = Number(f64::from(u.int(u.get(ammo_items, "length")?) as u32));
                    u.set(item_data, "ammoText", u.text(""))?;
                    j = Number(0.0);
                    while u.compare(j, ammo_l, Comparison::Less) {
                        u.iteration()?;
                        descr_name = u.coerce(
                            u.get(
                                u.send(
                                    u.get(this, "_itemDescriptor")?,
                                    "getItemDescription",
                                    &[u.at(ammo_items, j)?],
                                )?,
                                "name",
                            )?,
                            Kind::String,
                        );
                        if u.truth(descr_name) {
                            str = u.coerce(
                                u.plus(str, u.add(&[u.text("   "), descr_name, u.text("\x0a")])),
                                Kind::String,
                            );
                            {
                                let target_obj = item_data;
                                u.set(
                                    target_obj,
                                    "ammoText",
                                    u.plus(
                                        u.get(target_obj, "ammoText")?,
                                        u.plus(
                                            if u.equals(j, Number(0.0)) {
                                                u.text("")
                                            } else {
                                                u.text(", ")
                                            },
                                            descr_name,
                                        ),
                                    ),
                                )?
                            };
                        }
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                    }
                }
                u.set(descr_data, "ammo_text", u.get(item_data, "ammoText")?)?;
            } else {
                u.set(item_data, "ammoText", u.get(descr_data, "ammo_text")?)?;
            }
        }
        Ok(item_data)
    }

    fn create_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let seller = args.get(1).copied().unwrap_or(Number(-1.0));

        let seller_icons = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("factionItemIcons")],
        )?;
        let descr_data = u.send(
            u.get(this, "_itemDescriptor")?,
            "getItemDescription",
            &[dict_id],
        )?;
        let item_data = u.send(this, "createBaseItem", &[dict_id])?;
        let mut faction_id = Number(f64::from(u.int(seller)));
        if (u.truth(descr_data)) && (u.truth(u.get(descr_data, "sellers")?)) {
            if u.equals(
                u.get(
                    u.cast(u.get(descr_data, "sellers")?, u.class("Array")?),
                    "length",
                )?,
                Number(1.0),
            ) {
                faction_id = Number(f64::from(u.int(u.get(
                    u.at(u.get(descr_data, "sellers")?, Number(0.0))?,
                    "faction_id",
                )?)));
            } else {
                faction_id = Number(f64::from(u.int(Number(-1.0))));
            }
        }
        let seller_icon: Value = if (!u.equals(faction_id, Number(-1.0))) && (u.truth(seller_icons))
        {
            u.send(seller_icons, "getIcon", &[faction_id])?
        } else {
            Null
        };
        u.set(item_data, "sellerIcon", seller_icon)?;
        u.set(item_data, "factionId", faction_id)?;
        Ok(item_data)
    }

    fn create_item_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        if u.get(value, "dictId")?.missing() {
            u.set(value, "dictId", Number(70.0))?;
        }
        let item = u.send(
            this,
            "createItem",
            &[u.get(value, "dictId")?, u.get(value, "faction_id")?],
        )?;
        u.set(item, "value", u.get(value, "condition_or_stack")?)?;
        if !u.get(value, "double_handed")?.missing() {
            u.set(
                item,
                "oneHanded",
                Flag(!(u.truth(u.get(value, "double_handed")?))),
            )?;
        }
        if !u.get(value, "modifiers")?.missing() {
            u.set(
                item,
                "broken",
                u.send(this, "getItemBroken", &[u.get(value, "modifiers")?])?,
            )?;
            u.set(
                item,
                "modifiers",
                u.send(
                    u.cast(u.get(value, "modifiers")?, u.class("Array")?),
                    "concat",
                    &[u.get(item, "modifiersDefault")?],
                )?,
            )?;
        }
        if !u.get(value, "rarity_level")?.missing() {
            u.set(item, "rank", u.get(value, "rarity_level")?)?;
        }
        if u.truth(u.get(value, "cost")?) {
            u.set(item, "cost", u.get(value, "cost")?)?;
        }
        u.set(item, "camoItem", u.get(value, "camo_item")?)?;
        u.set(item, "decalItem", u.get(value, "decal_item")?)?;
        u.send(this, "updateItemTipText", &[item])?;
        Ok(item)
    }

    fn fill_modifier_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let modifier = Value::arg(args, 0);
        let mut prop_description: Value;

        let mut modifier_prop: Value;
        let mut prop_value: Value;
        let mut prop_post_fix: Value;
        let mut prop_prefix: Value;
        let mut style: Value;
        let mut prop_hint_tx: Value;
        u.set(
            this,
            "_propsDescriptor",
            u.send(
                u.class("survarium.data.PropertiesDescriptor")?,
                "getPropertiesDescriptor",
                &[u.text("properties")],
            )?,
        )?;
        let modificator_props = u.get(modifier, "props")?;
        u.set(modifier, "textValue", u.text(""))?;
        {
            let iteration_values = modificator_props;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier_prop = u.at(iteration_values, key_of)?;
                prop_value = Number(u.number(u.get(modifier_prop, "prop_value")?));
                if !u.equals(
                    prop_value,
                    Number(u.number(u.get(modifier_prop, "prop_value")?)),
                ) {
                    _ = Number(u.number(u.send(
                        u.class("survarium.Util")?,
                        "stringToNumber",
                        &[u.get(modifier_prop, "prop_value")?],
                    )?));
                }
                prop_description = u.send(
                    u.get(this, "_propsDescriptor")?,
                    "getPropertyDescription",
                    &[u.get(modifier_prop, "prop_id")?],
                )?;
                if u.truth(prop_description) {
                    prop_post_fix = u.coerce(
                        if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                            u.get(prop_description, "postfix")?
                        } else {
                            u.text("%")
                        },
                        Kind::String,
                    );
                    prop_prefix = u.coerce(
                        if u.compare(
                            u.get(modifier_prop, "prop_value")?,
                            Number(0.0),
                            Comparison::GreaterEqual,
                        ) {
                            u.text("+")
                        } else {
                            u.text("")
                        },
                        Kind::String,
                    );
                    style = u.coerce(
                        if ((u.equals(u.get(prop_description, "direction")?, Number(0.0)))
                            && (u.compare(
                                u.get(modifier_prop, "prop_value")?,
                                Number(0.0),
                                Comparison::Less,
                            )))
                            || ((u.equals(u.get(prop_description, "direction")?, Number(1.0)))
                                && (u.compare(
                                    u.get(modifier_prop, "prop_value")?,
                                    Number(0.0),
                                    Comparison::Greater,
                                )))
                        {
                            u.text("green")
                        } else {
                            u.text("red")
                        },
                        Kind::String,
                    );
                    prop_value = Number(u.number(
                        if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                            u.get(modifier_prop, "prop_value")?
                        } else {
                            Number((u.number(u.get(modifier_prop, "prop_value")?)) * (100.0))
                        },
                    ));
                    prop_hint_tx = u.coerce(
                        u.add(&[
                            u.get(prop_description, "prop_name")?,
                            u.text(": "),
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[
                                    u.add(&[
                                        prop_prefix,
                                        prop_value,
                                        if u.truth(prop_post_fix) {
                                            prop_post_fix
                                        } else {
                                            u.text("")
                                        },
                                    ]),
                                    style,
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
                                u.plus(prop_hint_tx, u.text("\x0a")),
                            ),
                        )?
                    };
                }
            }
        }
        Ok(Undefined)
    }

    fn fill_modifiers_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut prop_description: Value;
        let mut prop_post_fix: Value;
        let mut prop_prefix: Value;
        let mut style: Value;

        let mut modificator_props: Value;
        let mut modifier_prop: Value;
        let mut prop_value: Value;
        let mut prop_hint_tx: Value;
        let mut prop_hint: Value;
        u.set(
            this,
            "_propsDescriptor",
            u.send(
                u.class("survarium.data.PropertiesDescriptor")?,
                "getPropertiesDescriptor",
                &[u.text("properties")],
            )?,
        )?;
        let modifiers = u.get(value, "modifiers")?;
        if !(u.truth(modifiers)) {
            return Ok(Undefined);
        }
        let mut hint_text = u.text("");
        let props = u.construct(u.class("Object")?, &[])?;
        _ = u.coerce(u.get(value, "name")?, Kind::String);
        let mut i = Number(0.0);
        while u.compare(i, u.get(modifiers, "length")?, Comparison::Less) {
            u.iteration()?;
            modificator_props = u.get(u.at(modifiers, i)?, "props")?;
            u.set(u.at(modifiers, i)?, "textValue", u.text(""))?;
            {
                let iteration_values = modificator_props;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    modifier_prop = u.at(iteration_values, key_of)?;
                    if u.at(props, u.get(modifier_prop, "prop_id")?)?.missing() {
                        u.put(
                            props,
                            u.get(modifier_prop, "prop_id")?,
                            u.record(&[
                                ("prop_id", u.get(modifier_prop, "prop_id")?),
                                ("prop_value", Number(0.0)),
                                ("modifier", u.at(modifiers, i)?),
                            ]),
                        )?;
                    }
                    prop_value = Number(u.number(u.get(modifier_prop, "prop_value")?));
                    if !u.equals(
                        prop_value,
                        Number(u.number(u.get(modifier_prop, "prop_value")?)),
                    ) {
                        prop_value = Number(u.number(u.send(
                            u.class("survarium.Util")?,
                            "stringToNumber",
                            &[u.get(modifier_prop, "prop_value")?],
                        )?));
                    }
                    {
                        let target_obj = u.at(props, u.get(modifier_prop, "prop_id")?)?;
                        u.set(
                            target_obj,
                            "prop_value",
                            u.plus(u.get(target_obj, "prop_value")?, prop_value),
                        )?
                    };
                    prop_description = u.send(
                        u.get(this, "_propsDescriptor")?,
                        "getPropertyDescription",
                        &[u.get(modifier_prop, "prop_id")?],
                    )?;
                    if u.truth(prop_description) {
                        prop_post_fix = u.coerce(
                            if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                                u.get(prop_description, "postfix")?
                            } else {
                                u.text("%")
                            },
                            Kind::String,
                        );
                        prop_prefix = u.coerce(
                            if u.compare(
                                u.get(modifier_prop, "prop_value")?,
                                Number(0.0),
                                Comparison::GreaterEqual,
                            ) {
                                u.text("+")
                            } else {
                                u.text("")
                            },
                            Kind::String,
                        );
                        style = u.coerce(
                            if ((u.equals(u.get(prop_description, "direction")?, Number(0.0)))
                                && (u.compare(
                                    u.get(modifier_prop, "prop_value")?,
                                    Number(0.0),
                                    Comparison::Less,
                                )))
                                || ((u.equals(u.get(prop_description, "direction")?, Number(1.0)))
                                    && (u.compare(
                                        u.get(modifier_prop, "prop_value")?,
                                        Number(0.0),
                                        Comparison::Greater,
                                    )))
                            {
                                u.text("green")
                            } else {
                                u.text("red")
                            },
                            Kind::String,
                        );
                        prop_value = Number(u.number(
                            if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                                u.get(modifier_prop, "prop_value")?
                            } else {
                                Number((u.number(u.get(modifier_prop, "prop_value")?)) * (100.0))
                            },
                        ));
                        prop_hint_tx = u.coerce(
                            u.add(&[
                                u.get(prop_description, "prop_name")?,
                                u.text(": "),
                                u.send(
                                    u.class("survarium.Util")?,
                                    "styledChar",
                                    &[
                                        u.add(&[
                                            prop_prefix,
                                            prop_value,
                                            if u.truth(prop_post_fix) {
                                                prop_post_fix
                                            } else {
                                                u.text("")
                                            },
                                        ]),
                                        style,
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
                                    u.plus(prop_hint_tx, u.text("\x0a")),
                                ),
                            )?
                        };
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        {
            let iteration_values = props;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier_prop = u.at(iteration_values, key_of)?;
                prop_description = u.send(
                    u.get(this, "_propsDescriptor")?,
                    "getPropertyDescription",
                    &[u.get(modifier_prop, "prop_id")?],
                )?;
                if u.truth(prop_description) {
                    if u.get(prop_description, "postfix")?.missing() {
                        u.set(prop_description, "postfix", u.text(""))?;
                    }
                    prop_post_fix = u.coerce(
                        if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                            u.get(prop_description, "postfix")?
                        } else {
                            u.text("%")
                        },
                        Kind::String,
                    );
                    prop_prefix = u.coerce(
                        if u.compare(
                            u.get(modifier_prop, "prop_value")?,
                            Number(0.0),
                            Comparison::GreaterEqual,
                        ) {
                            u.text("+")
                        } else {
                            u.text("")
                        },
                        Kind::String,
                    );
                    if u.get(prop_description, "modifier_type")?.missing() {
                        u.set(prop_description, "modifier_type", Number(2.0))?;
                        u.set(
                            prop_description,
                            "modifier_type",
                            u.get(modifier_prop, "modifier_type")?,
                        )?;
                    }
                    prop_value = Number(u.number(
                        if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                            u.get(modifier_prop, "prop_value")?
                        } else {
                            Number((u.number(u.get(modifier_prop, "prop_value")?)) * (100.0))
                        },
                    ));
                    prop_value = Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "round",
                            &[Number((u.number(prop_value)) / (0.01))],
                        )?)) * (0.01),
                    );
                    style = u.coerce(
                        if ((u.equals(u.get(prop_description, "direction")?, Number(0.0)))
                            && (u.compare(
                                u.get(modifier_prop, "prop_value")?,
                                Number(0.0),
                                Comparison::Less,
                            )))
                            || ((u.equals(u.get(prop_description, "direction")?, Number(1.0)))
                                && (u.compare(
                                    u.get(modifier_prop, "prop_value")?,
                                    Number(0.0),
                                    Comparison::Greater,
                                )))
                        {
                            u.text("green")
                        } else {
                            u.text("red")
                        },
                        Kind::String,
                    );
                    prop_hint = u.coerce(
                        u.add(&[
                            u.get(prop_description, "prop_name")?,
                            u.text(": "),
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[u.add(&[prop_prefix, prop_value, prop_post_fix]), style],
                            )?,
                        ]),
                        Kind::String,
                    );
                    if !(u.truth(u.path(modifier_prop, &["modifier", "textValue"])?)) {
                        u.set(u.get(modifier_prop, "modifier")?, "textValue", prop_hint)?;
                    }
                    hint_text = u.coerce(
                        u.plus(hint_text, u.plus(prop_hint, u.text("\x0a"))),
                        Kind::String,
                    );
                }
            }
        }
        u.set(value, "modifiersDescription", hint_text)?;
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
        let value = Value::arg(args, 0);

        let mut reward: Value;
        let mut item_data: Value;
        let l = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            reward = u.at(value, i)?;
            if u.equals(u.get(reward, "type")?, Number(3.0)) {
                item_data = u.send(this, "createBaseItem", &[u.get(reward, "param")?])?;
                if u.truth(u.get(item_data, "isStack")?) {
                    u.set(item_data, "value", u.get(reward, "amount")?)?;
                }
                u.set(item_data, "tipText", u.get(item_data, "name")?)?;
                u.set(reward, "data", item_data)?;
            } else if u.equals(u.get(reward, "type")?, Number(0.0)) {
                item_data = u.construct(u.class("survarium.data.ItemData")?, &[])?;
                u.set(
                    item_data,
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
                u.set(item_data, "value", u.get(reward, "amount")?)?;
                u.set(item_data, "name", u.text(""))?;
                u.set(item_data, "isStack", Flag(true))?;
                u.set(item_data, "superCategory", Number(5.0))?;
                u.set(
                    item_data,
                    "tipText",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("experience")],
                    )?,
                )?;
                u.set(reward, "data", item_data)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_item_tip_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let lvl_tip = u.coerce(
            if !u.equals(u.get(item, "superCategory")?, Number(5.0)) {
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
        let tip_str = u.coerce(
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
                if u.truth(lvl_tip) {
                    u.plus(
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[u.text(" \x0a"), u.text("small")],
                        )?,
                        lvl_tip,
                    )
                } else {
                    u.text("")
                },
            ]),
            Kind::String,
        );
        u.set(item, "tipText", tip_str)?;
        Ok(Undefined)
    }

    fn get_fail_modifiers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_data = Value::arg(args, 0);

        let mut v_modifiers_icon_container: Value;
        let mut icon: Value;
        let modifiers = if !u.get(v_data, "modifiers")?.missing() {
            u.get(v_data, "modifiers")?
        } else {
            u.list(&[])
        };
        let modificators = u.list(&[]);
        let mut j = Number(0.0);
        while u.compare(j, u.get(modifiers, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(modifiers, j)?, "state")?, Number(1.0)) {
                v_modifiers_icon_container = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("modifiers")],
                )?;
                icon = u.send(
                    v_modifiers_icon_container,
                    "getIcon",
                    &[u.get(u.at(modifiers, j)?, "icon")?],
                )?;
                u.send(
                    modificators,
                    "push",
                    &[u.record(&[
                        ("name", u.get(u.at(modifiers, j)?, "name")?),
                        ("props", u.get(u.at(modifiers, j)?, "props")?),
                        ("icon", icon),
                        ("state", u.get(u.at(modifiers, j)?, "state")?),
                        (
                            "fix_time_general",
                            u.get(u.at(modifiers, j)?, "fix_time_general")?,
                        ),
                        (
                            "fix_cost_general",
                            u.get(u.at(modifiers, j)?, "fix_cost_general")?,
                        ),
                        (
                            "fix_cost_gold",
                            u.get(u.at(modifiers, j)?, "fix_cost_gold")?,
                        ),
                    ])],
                )?;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        u.send(this, "fillModifiersNames", &[modificators])?;
        Ok(modificators)
    }

    fn fill_modifiers_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let modificators = Value::arg(args, 0);

        let mut hint_text: Value;
        let mut modificator_props: Value;
        let mut modifier_prop: Value;
        let mut prop_description: Value;
        let mut prop_post_fix: Value;
        let mut prop_prefix: Value;
        let mut prop_value: Value;
        let mut style: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.get(modificators, "length")?, Comparison::Less) {
            u.iteration()?;
            hint_text = u.text("");
            modificator_props = u.get(u.at(modificators, i)?, "props")?;
            {
                let iteration_values = modificator_props;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    modifier_prop = u.at(iteration_values, key_of)?;
                    prop_description = u.send(
                        u.get(this, "_propsDescriptor")?,
                        "getPropertyDescription",
                        &[u.get(modifier_prop, "prop_id")?],
                    )?;
                    if u.truth(prop_description) {
                        if u.get(prop_description, "postfix")?.missing() {
                            u.set(prop_description, "postfix", u.text(""))?;
                        }
                        prop_post_fix = u.coerce(
                            if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                                u.get(prop_description, "postfix")?
                            } else {
                                u.text("%")
                            },
                            Kind::String,
                        );
                        prop_prefix = u.coerce(
                            if u.compare(
                                u.get(modifier_prop, "prop_value")?,
                                Number(0.0),
                                Comparison::GreaterEqual,
                            ) {
                                u.text("+")
                            } else {
                                u.text("")
                            },
                            Kind::String,
                        );
                        if u.get(prop_description, "modifier_type")?.missing() {
                            u.set(prop_description, "modifier_type", Number(2.0))?;
                            u.set(
                                prop_description,
                                "modifier_type",
                                u.get(modifier_prop, "modifier_type")?,
                            )?;
                        }
                        if u.equals(u.get(prop_description, "modifier_type")?, Number(2.0)) {
                            return Err(Fault::Rejected);
                        }
                        prop_value = Number(u.number(
                            if u.equals(u.get(prop_description, "modifier_type")?, Number(0.0)) {
                                u.get(modifier_prop, "prop_value")?
                            } else {
                                Number((u.number(u.get(modifier_prop, "prop_value")?)) * (100.0))
                            },
                        ));
                        style = u.coerce(
                            if ((u.equals(u.get(prop_description, "direction")?, Number(0.0)))
                                && (u.compare(
                                    u.get(modifier_prop, "prop_value")?,
                                    Number(0.0),
                                    Comparison::Less,
                                )))
                                || ((u.equals(u.get(prop_description, "direction")?, Number(1.0)))
                                    && (u.compare(
                                        u.get(modifier_prop, "prop_value")?,
                                        Number(0.0),
                                        Comparison::Greater,
                                    )))
                            {
                                u.text("green")
                            } else {
                                u.text("red")
                            },
                            Kind::String,
                        );
                        hint_text = u.coerce(
                            u.plus(
                                hint_text,
                                u.add(&[
                                    u.get(prop_description, "prop_name")?,
                                    u.text(": "),
                                    u.send(
                                        u.class("survarium.Util")?,
                                        "styledChar",
                                        &[
                                            u.add(&[
                                                prop_prefix,
                                                if u.equals(
                                                    Number(f64::from(u.int(prop_value))),
                                                    prop_value,
                                                ) {
                                                    u.send(prop_value, "toString", &[])?
                                                } else {
                                                    u.send(prop_value, "toFixed", &[Number(1.0)])?
                                                },
                                                prop_post_fix,
                                            ]),
                                            style,
                                        ],
                                    )?,
                                    u.text("\x0a"),
                                ]),
                            ),
                            Kind::String,
                        );
                    }
                }
            }
            u.set(u.at(modificators, i)?, "name", hint_text)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_item_broken(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut modifier: Value;
        if !(u.truth(value)) {
            return Ok(Flag(false));
        }
        let l = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            modifier = u.at(value, i)?;
            if u.truth(u.get(modifier, "state")?) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Flag(false))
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
