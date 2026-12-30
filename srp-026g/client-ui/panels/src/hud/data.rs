use super::*;

pub mod icon_container {
    use super::*;
    pub const ICON_CONTAINER: Panel = Panel {
        name: "survarium.data.IconContainer",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_ids", Kind::Reference),
            Method("getInstance", get_instance),
        ],
        instance: &[
            Field("rows", Kind::Uint),
            Field("columns", Kind::Uint),
            Field("_icons", Kind::Reference),
            Field("_cut", Kind::Reference),
            Method("getIcon", get_icon),
            Method("setIcon", set_icon),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_instance(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.at(u.get(this, "_ids")?, value)
    }

    fn get_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if !(u.truth(u.at(u.get(this, "_icons")?, icon_id)?)) {
            u.put(
                u.get(this, "_icons")?,
                icon_id,
                u.send(this, "_cut", &[icon_id])?,
            )?;
        }
        let bmp = u.construct(
            u.class("Bitmap")?,
            &[
                u.at(u.get(this, "_icons")?, icon_id)?,
                u.get(u.class("PixelSnapping")?, "ALWAYS")?,
            ],
        )?;
        u.set(bmp, "smoothing", Flag(true))?;
        let icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
        u.send(icon, "loadImage", &[bmp])?;
        Ok(icon)
    }

    fn set_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let bitmap_data = Value::arg(args, 1);
        u.put(u.get(this, "_icons")?, icon_id, bitmap_data)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.text("[IconContainer]"))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ids", u.construct(u.class("Dictionary")?, &[])?)?;
        Ok(Undefined)
    }

    fn build_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let c = Number(f64::from(u.int(if u.truth(u.get(outer, "vertical")?) {
            Number(f64::from(u.int(Number(
                (u.number(id)) / (u.number(u.path(outer, &["$this", "rows"])?)),
            ))))
        } else {
            Number((u.number(id)) % (u.number(u.path(outer, &["$this", "columns"])?)))
        })));
        let r = Number(f64::from(u.int(if u.truth(u.get(outer, "vertical")?) {
            Number((u.number(id)) % (u.number(u.path(outer, &["$this", "rows"])?)))
        } else {
            Number(f64::from(u.int(Number(
                (u.number(id)) / (u.number(u.path(outer, &["$this", "columns"])?)),
            ))))
        })));
        let icon_bmp_data = u.construct(
            u.class("BitmapData")?,
            &[
                u.get(outer, "iconW")?,
                u.get(outer, "iconH")?,
                Flag(true),
                Number(0.0),
            ],
        )?;
        let mat = u.construct(u.class("Matrix")?, &[])?;
        if u.truth(u.get(outer, "atStart")?) {
            u.send(
                mat,
                "translate",
                &[
                    Number(
                        ((-(u.number(u.plus(u.get(outer, "iconW")?, u.get(outer, "stepH")?))))
                            * (u.number(c)))
                            - (u.number(u.get(outer, "stepH")?)),
                    ),
                    Number(
                        ((-(u.number(u.plus(u.get(outer, "iconH")?, u.get(outer, "stepV")?))))
                            * (u.number(r)))
                            - (u.number(u.get(outer, "stepV")?)),
                    ),
                ],
            )?;
        } else {
            u.send(
                mat,
                "translate",
                &[
                    Number(
                        (-(u.number(u.plus(u.get(outer, "iconW")?, u.get(outer, "stepH")?))))
                            * (u.number(c)),
                    ),
                    Number(
                        (-(u.number(u.plus(u.get(outer, "iconH")?, u.get(outer, "stepV")?))))
                            * (u.number(r)),
                    ),
                ],
            )?;
        }
        u.send(
            icon_bmp_data,
            "draw",
            &[
                u.get(outer, "iconBitmap")?,
                mat,
                Null,
                Null,
                u.construct(
                    u.class("Rectangle")?,
                    &[
                        Number(0.0),
                        Number(0.0),
                        u.get(outer, "iconW")?,
                        u.get(outer, "iconH")?,
                    ],
                )?,
            ],
        )?;
        Ok(icon_bmp_data)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            (
                "iconW",
                Number(f64::from(u.int(Value::arg(args, 1)) as u32)),
            ),
            (
                "iconH",
                Number(f64::from(u.int(Value::arg(args, 2)) as u32)),
            ),
            ("iconBitmap", Value::arg(args, 3)),
            (
                "vertical",
                Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false)))),
            ),
            (
                "stepH",
                Number(f64::from(
                    u.int(args.get(6).copied().unwrap_or(Number(0.0))) as u32,
                )),
            ),
            (
                "stepV",
                Number(f64::from(
                    u.int(args.get(7).copied().unwrap_or(Number(0.0))) as u32,
                )),
            ),
            (
                "atStart",
                Flag(u.truth(args.get(8).copied().unwrap_or(Flag(true)))),
            ),
        ]);
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_icons", u.construct(u.class("Array")?, &[])?)?;
        u.base_init(this, "Object", &[])?;
        u.put(
            u.get(u.class("survarium.data.IconContainer")?, "_ids")?,
            name,
            this,
        )?;
        u.set(
            this,
            "columns",
            u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.path(scope, &["iconBitmap", "width"])?))
                        / (u.number(u.plus(u.get(scope, "iconW")?, u.get(scope, "stepH")?))),
                )],
            )?,
        )?;
        u.set(
            this,
            "rows",
            u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.path(scope, &["iconBitmap", "height"])?))
                        / (u.number(u.plus(u.get(scope, "iconH")?, u.get(scope, "stepV")?))),
                )],
            )?,
        )?;
        u.set(this, "_cut", u.bind(scope, build_callback))?;
        Ok(Undefined)
    }
}

pub mod item_data {
    use super::*;
    pub const ITEM_DATA: Panel = Panel {
        name: "survarium.data.ItemData",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("superCategory", Kind::Uint),
            Field("category", Kind::Uint),
            Field("value", Kind::Uint),
            Field("count", Kind::Uint),
            Field("dictId", Kind::Uint),
            Field("itemId", Kind::Uint),
            Field("iconId", Kind::Uint),
            Field("factionId", Kind::Uint),
            Field("descriptor", Kind::Uint),
            Field("cost", Kind::Uint),
            Field("premiumCost", Kind::Uint),
            Field("price", Kind::Uint),
            Field("itemLevel", Kind::Uint),
            Read("equipmentLevel", get_equipment_level),
            Field("matchMakingLevel", Kind::Uint),
            Field("clipSize", Kind::Uint),
            Field("itemSize", Kind::Number),
            Field("quickSlotItemSize", Kind::Number),
            Field("requiredBags", Kind::Number),
            Field("clipsInBag", Kind::Number),
            Field("repairCostRatio", Kind::Number),
            Field("sellerLevel", Kind::Uint),
            Field("slotId", Kind::Uint),
            Field("slotTarget", Kind::Uint),
            Field("weaponTarget", Kind::Uint),
            Field("index", Kind::Uint),
            Field("type", Kind::Uint),
            Field("weight", Kind::Number),
            Field("rank", Kind::Uint),
            Field("repairTime", Kind::Uint),
            Field("repairTimeDelta", Kind::Uint),
            Field("timeDelta", Kind::Uint),
            Field("camoAvailable", Kind::Uint),
            Field("decalAvailable", Kind::Uint),
            Field("upgradesAvailable", Kind::Uint),
            Field("modifierUpgraded", Kind::Uint),
            Field("rerollTime", Kind::Uint),
            Field("dragEnabled", Kind::Boolean),
            Field("isWeapon", Kind::Boolean),
            Field("usable", Kind::Boolean),
            Field("showed", Kind::Boolean),
            Field("isNew", Kind::Boolean),
            Field("enabled", Kind::Boolean),
            Field("isStack", Kind::Boolean),
            Field("oneHanded", Kind::Boolean),
            Field("buyable", Kind::Boolean),
            Field("buyValue", Kind::Boolean),
            Field("canBuy", Kind::Boolean),
            Field("equipped", Kind::Boolean),
            Field("isPremium", Kind::Boolean),
            Field("broken", Kind::Boolean),
            Field("fromBundle", Kind::Boolean),
            Field("name", Kind::String),
            Field("itemDescription", Kind::String),
            Field("modifiersDescription", Kind::String),
            Field("tipText", Kind::String),
            Field("lockText", Kind::String),
            Field("unlockLevelLabel", Kind::String),
            Field("modifiers", Kind::Reference),
            Field("modifiersDefault", Kind::Reference),
            Field("properties", Kind::Reference),
            Field("sellers", Kind::Reference),
            Field("ammoText", Kind::String),
            Field("_upgrades", Kind::Reference),
            Field("camoItem", Kind::Int),
            Field("decalItem", Kind::Reference),
            Field("additionalSlots", Kind::Reference),
            Field("content", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("dragIcon", Kind::Reference),
            Field("messIcon", Kind::Reference),
            Field("sellerIcon", Kind::Reference),
            Write("upgrades", set_upgrades),
            Read("upgrades", get_upgrades),
            Method("clone", clone),
        ],
        start: None,
        create: Some(build),
    };

    fn get_equipment_level(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "superCategory")?, Number(5.0)) {
            return Ok(Number(0.0));
        }
        Ok(Number(f64::from(u.int(u.send(
            u.class("survarium.Util")?,
            "equipmentLevel",
            &[u.get(this, "itemLevel")?],
        )?) as u32)))
    }

    fn set_upgrades(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_upgrades", value)?;
        Ok(Undefined)
    }

    fn get_upgrades(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_upgrades")
    }

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let item_data = u.construct(u.class("survarium.data.ItemData")?, &[])?;
        let origin = u.cast(this, u.class("survarium.data.ItemData")?);
        if u.truth(u.get(origin, "icon")?) {
            u.set(
                item_data,
                "icon",
                u.send(u.get(origin, "icon")?, "clone", &[])?,
            )?;
        }
        if u.truth(u.get(origin, "dragIcon")?) {
            u.set(
                item_data,
                "dragIcon",
                u.send(u.get(origin, "dragIcon")?, "clone", &[])?,
            )?;
        }
        if u.truth(u.get(origin, "messIcon")?) {
            u.set(
                item_data,
                "messIcon",
                u.send(u.get(origin, "messIcon")?, "clone", &[])?,
            )?;
        }
        if u.truth(u.get(origin, "sellerIcon")?) {
            u.set(
                item_data,
                "sellerIcon",
                u.send(u.get(origin, "sellerIcon")?, "clone", &[])?,
            )?;
        }
        u.set(item_data, "name", u.get(origin, "name")?)?;
        u.set(item_data, "decalItem", u.get(origin, "decalItem")?)?;
        u.set(item_data, "camoItem", u.get(origin, "camoItem")?)?;
        u.set(item_data, "upgrades", u.get(origin, "upgrades")?)?;
        u.set(item_data, "ammoText", u.get(origin, "ammoText")?)?;
        u.set(item_data, "superCategory", u.get(origin, "superCategory")?)?;
        u.set(item_data, "category", u.get(origin, "category")?)?;
        u.set(item_data, "value", u.get(origin, "value")?)?;
        u.set(item_data, "count", u.get(origin, "count")?)?;
        u.set(item_data, "dictId", u.get(origin, "dictId")?)?;
        u.set(item_data, "itemId", u.get(origin, "itemId")?)?;
        u.set(item_data, "iconId", u.get(origin, "iconId")?)?;
        u.set(item_data, "factionId", u.get(origin, "factionId")?)?;
        u.set(item_data, "descriptor", u.get(origin, "descriptor")?)?;
        u.set(item_data, "cost", u.get(origin, "cost")?)?;
        u.set(item_data, "price", u.get(origin, "price")?)?;
        u.set(item_data, "itemLevel", u.get(origin, "itemLevel")?)?;
        u.set(item_data, "clipSize", u.get(origin, "clipSize")?)?;
        u.set(item_data, "itemSize", u.get(origin, "itemSize")?)?;
        u.set(
            item_data,
            "quickSlotItemSize",
            u.get(origin, "quickSlotItemSize")?,
        )?;
        u.set(item_data, "requiredBags", u.get(origin, "requiredBags")?)?;
        u.set(item_data, "clipsInBag", u.get(origin, "clipsInBag")?)?;
        u.set(
            item_data,
            "repairCostRatio",
            u.get(origin, "repairCostRatio")?,
        )?;
        u.set(
            item_data,
            "modifierUpgraded",
            u.get(origin, "modifierUpgraded")?,
        )?;
        u.set(item_data, "sellerLevel", u.get(origin, "sellerLevel")?)?;
        u.set(item_data, "slotId", u.get(origin, "slotId")?)?;
        u.set(item_data, "slotTarget", u.get(origin, "slotTarget")?)?;
        u.set(item_data, "weaponTarget", u.get(origin, "weaponTarget")?)?;
        u.set(item_data, "index", u.get(origin, "index")?)?;
        u.set(item_data, "type", u.get(origin, "type")?)?;
        u.set(item_data, "weight", u.get(origin, "weight")?)?;
        u.set(item_data, "rank", u.get(origin, "rank")?)?;
        u.set(item_data, "repairTime", u.get(origin, "repairTime")?)?;
        u.set(
            item_data,
            "repairTimeDelta",
            u.get(origin, "repairTimeDelta")?,
        )?;
        u.set(item_data, "camoAvailable", u.get(origin, "camoAvailable")?)?;
        u.set(
            item_data,
            "decalAvailable",
            u.get(origin, "decalAvailable")?,
        )?;
        u.set(
            item_data,
            "upgradesAvailable",
            u.get(origin, "upgradesAvailable")?,
        )?;
        u.set(item_data, "isWeapon", u.get(origin, "isWeapon")?)?;
        u.set(item_data, "usable", u.get(origin, "usable")?)?;
        u.set(item_data, "showed", u.get(origin, "showed")?)?;
        u.set(item_data, "isNew", u.get(origin, "isNew")?)?;
        u.set(item_data, "enabled", u.get(origin, "enabled")?)?;
        u.set(item_data, "isStack", u.get(origin, "isStack")?)?;
        u.set(item_data, "oneHanded", u.get(origin, "oneHanded")?)?;
        u.set(item_data, "buyable", u.get(origin, "buyable")?)?;
        u.set(item_data, "buyValue", u.get(origin, "buyValue")?)?;
        u.set(item_data, "canBuy", u.get(origin, "canBuy")?)?;
        u.set(item_data, "equipped", u.get(origin, "equipped")?)?;
        u.set(item_data, "isPremium", u.get(origin, "isPremium")?)?;
        u.set(item_data, "name", u.get(origin, "name")?)?;
        u.set(
            item_data,
            "itemDescription",
            u.get(origin, "itemDescription")?,
        )?;
        u.set(
            item_data,
            "modifiersDescription",
            u.get(origin, "modifiersDescription")?,
        )?;
        u.set(item_data, "tipText", u.get(origin, "tipText")?)?;
        u.set(item_data, "lockText", u.get(origin, "lockText")?)?;
        u.set(
            item_data,
            "unlockLevelLabel",
            u.get(origin, "unlockLevelLabel")?,
        )?;
        u.set(item_data, "modifiers", u.get(origin, "modifiers")?)?;
        u.set(
            item_data,
            "modifiersDefault",
            u.get(origin, "modifiersDefault")?,
        )?;
        u.set(item_data, "properties", u.get(origin, "properties")?)?;
        u.set(item_data, "sellers", u.get(origin, "sellers")?)?;
        u.set(item_data, "broken", u.get(origin, "broken")?)?;
        u.set(item_data, "equipped", u.get(origin, "equipped")?)?;
        u.set(item_data, "fromBundle", u.get(origin, "fromBundle")?)?;
        u.set(
            item_data,
            "additionalSlots",
            u.get(origin, "additionalSlots")?,
        )?;
        Ok(item_data)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "itemSize", Number(0.0))?;
        u.set(this, "quickSlotItemSize", Number(0.0))?;
        u.set(this, "requiredBags", Number(0.0))?;
        u.set(this, "clipsInBag", Number(0.0))?;
        u.set(this, "repairCostRatio", Number(0.0))?;
        u.set(this, "weight", Number(0.0))?;
        u.base_init(this, "Object", &[])?;
        Ok(Undefined)
    }
}

pub mod item_descriptor {
    use super::*;
    pub const ITEM_DESCRIPTOR: Panel = Panel {
        name: "survarium.data.ItemDescriptor",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_descriptors", Kind::Reference),
            Method("getItemDescriptor", get_item_descriptor),
        ],
        instance: &[
            Field("_itemDescriptors", Kind::Reference),
            Field("_inventoryItems", Kind::Reference),
            Field("_inventoryItemsDict", Kind::Reference),
            Field("_descriptorName", Kind::String),
            Method("addFakeItemsToDictionary", add_fake_items_to_dictionary),
            Method("setItemsDictionary", set_items_dictionary),
            Method("getItemDescription", get_item_description),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_item_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let descriptor_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.at(u.get(this, "_descriptors")?, descriptor_name)
    }

    fn add_fake_items_to_dictionary(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_itemDescriptors")?)) {
            u.set(
                this,
                "_itemDescriptors",
                u.construct(u.class("Dictionary")?, &[])?,
            )?;
        }
        let d = u.list(&[
            u.record(&[
                ("dictId", Number(0.0)),
                ("itemLevel", Number(1.0)),
                ("name", u.text("item_debug_0")),
                ("is_stack", Flag(false)),
                ("category", Number(0.0)),
                ("icon", Number(0.0)),
            ]),
            u.record(&[
                ("dictId", Number(1.0)),
                ("itemLevel", Number(2.0)),
                ("name", u.text("item_debug_1")),
                ("is_stack", Flag(false)),
                ("category", Number(0.0)),
                ("icon", Number(1.0)),
            ]),
            u.record(&[
                ("dictId", Number(2.0)),
                ("itemLevel", Number(3.0)),
                ("name", u.text("item_debug_2")),
                ("is_stack", Flag(true)),
                ("category", Number(1.0)),
                ("icon", Number(2.0)),
            ]),
            u.record(&[
                ("dictId", Number(3.0)),
                ("itemLevel", Number(4.0)),
                ("name", u.text("item_debug_3")),
                ("is_stack", Flag(true)),
                ("category", Number(1.0)),
                ("icon", Number(3.0)),
            ]),
        ]);
        let mut i = Number(0.0);

        while u.compare(i, u.get(d, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "_itemDescriptors")?,
                u.get(u.at(d, i)?, "dictId")?,
                u.at(d, i)?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_items_dictionary(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let d = Value::arg(args, 0);

        if d.missing() {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_itemDescriptors",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(d, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.truth(u.get(u.at(d, i)?, "is_stack")?))
                && (u.get(u.at(d, i)?, "clip_size")?.missing())
            {
                u.set(u.at(d, i)?, "clip_size", Number(1.0))?;
            }
            u.put(
                u.get(this, "_itemDescriptors")?,
                u.get(u.at(d, i)?, "dictId")?,
                u.at(d, i)?,
            )?;
            if u.get(u.at(d, i)?, "item_properties")?.missing() {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_item_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.at(u.get(this, "_itemDescriptors")?, dict_id)?.missing() {
            return u.construct(u.class("Object")?, &[]);
        }
        u.at(u.get(this, "_itemDescriptors")?, dict_id)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_descriptors", u.construct(u.class("Object")?, &[])?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let descriptor_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_descriptorName", descriptor_name)?;
        u.put(
            u.get(u.class("survarium.data.ItemDescriptor")?, "_descriptors")?,
            u.get(this, "_descriptorName")?,
            this,
        )?;
        Ok(Undefined)
    }
}

pub mod properties_descriptor {
    use super::*;
    pub const PROPERTIES_DESCRIPTOR: Panel = Panel {
        name: "survarium.data.PropertiesDescriptor",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_descriptors", Kind::Reference),
            Method("getPropertiesDescriptor", get_properties_descriptor),
        ],
        instance: &[
            Field("_propertyDescriptors", Kind::Reference),
            Field("_descriptorName", Kind::String),
            Method("setPropertiesDictionary", set_properties_dictionary),
            Method("getPropertyDescription", get_property_description),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_properties_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let descriptor_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.at(u.get(this, "_descriptors")?, descriptor_name)
    }

    fn set_properties_dictionary(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let d = Value::arg(args, 0);

        if d.missing() {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_propertyDescriptors",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(d, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "_propertyDescriptors")?,
                u.get(u.at(d, i)?, "prop_id")?,
                u.at(d, i)?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_property_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.at(u.get(this, "_propertyDescriptors")?, prop_id)?
            .missing()
        {
            return u.construct(u.class("Object")?, &[]);
        }
        u.at(u.get(this, "_propertyDescriptors")?, prop_id)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_descriptors", u.construct(u.class("Object")?, &[])?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let descriptor_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_descriptorName", descriptor_name)?;
        u.put(
            u.get(
                u.class("survarium.data.PropertiesDescriptor")?,
                "_descriptors",
            )?,
            u.get(this, "_descriptorName")?,
            this,
        )?;
        Ok(Undefined)
    }
}
