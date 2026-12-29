use super::*;

pub mod armour_progress {
    use super::*;
    pub const ARMOUR_PROGRESS: Panel = Panel {
        name: "survarium.player.ArmourProgress",
        base: "Object",
        interfaces: &[],
        shared: &[Method("nearest", nearest)],
        instance: &[
            Field("_key", Kind::String),
            Field("_pieces", Kind::Reference),
            Field("_missing", Kind::Reference),
            Field("_lines", Kind::Reference),
            Field("_skillPoints", Kind::Reference),
            Read("key", get_key),
            Read("total", get_total),
            Read("count", get_count),
            Read("complete", get_complete),
            Read("lines", get_lines),
            Read("skillPoints", get_skill_points),
            Read("fraction", get_fraction),
            Method("icons", icons),
        ],
        start: None,
        create: Some(build),
    };

    fn nearest(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let worn = Value::arg(args, 0);
        let mut best = Null;

        let mut id: Value;
        let mut set: Value;
        let mut candidate: Value;
        let seen = u.record(&[]);
        {
            let iteration_values = worn;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                set = u.send(u.class("survarium.item.ArmourSet")?, "of", &[id])?;
                if (set.missing()) || (u.truth(u.at(seen, u.get(set, "key")?)?)) {
                    continue;
                }
                u.put(seen, u.get(set, "key")?, Flag(true))?;
                candidate =
                    u.construct(u.class("survarium.player.ArmourProgress")?, &[set, worn])?;
                if !(u.truth(u.get(set, "hasBonus")?)) {
                    continue;
                }
                if ((best.missing())
                    || (u.compare(
                        u.path(candidate, &["_missing", "length"])?,
                        u.path(best, &["_missing", "length"])?,
                        Comparison::Less,
                    )))
                    || ((u.equals(
                        u.path(candidate, &["_missing", "length"])?,
                        u.path(best, &["_missing", "length"])?,
                    )) && (u.compare(
                        u.get(candidate, "total")?,
                        u.get(best, "total")?,
                        Comparison::Greater,
                    )))
                {
                    best = candidate;
                }
            }
        }
        Ok(best)
    }

    fn get_key(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_key")?, Kind::String))
    }

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_pieces", "length"])?),
        )))
    }

    fn get_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(
            (u.number(u.get(this, "total")?)) - (u.number(u.path(this, &["_missing", "length"])?)),
        )))))
    }

    fn get_complete(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.equals(
            u.path(this, &["_missing", "length"])?,
            Number(0.0),
        )))
    }

    fn get_lines(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_lines")
    }

    fn get_skill_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_skillPoints")
    }

    fn get_fraction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.get(this, "count")?, u.text(" / "), u.get(this, "total")?]),
            Kind::String,
        ))
    }

    fn icons(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let max_width = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut id: Value;
        let mut worn: Value;
        let mut cell: Value;
        let mut row: Value;
        let mut in_row: Value;
        let mut pixels: Value;
        let mut image: Value;
        let strip = u.construct(u.class("Sprite")?, &[])?;
        u.set(strip, "name", u.text("setPieces"))?;
        u.set(
            strip,
            "mouseEnabled",
            u.set(strip, "mouseChildren", Flag(false))?,
        )?;
        let columns = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number((u.number(max_width)) / (56.0))],
                )?,
            ],
        )?)));
        let rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "total")?)) / (u.number(columns)),
            )],
        )?)));
        let across = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number((u.number(u.get(this, "total")?)) / (u.number(rows)))],
        )?)));
        let pitch = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(76.0),
                u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number((u.number(max_width)) / (u.number(across)))],
                )?,
            ],
        )?)));
        let height = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number(((u.number(pitch)) * (83.0)) / (171.0))],
        )?)));
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "total")?, Comparison::Less) {
            u.iteration()?;
            id = Number(f64::from(u.int(u.at(u.get(this, "_pieces")?, i)?) as u32));
            worn = Flag(u.compare(
                u.send(u.get(this, "_missing")?, "indexOf", &[id])?,
                Number(0.0),
                Comparison::Less,
            ));
            cell = u.construct(u.class("Sprite")?, &[])?;
            u.set(cell, "name", u.plus(u.text("piece"), id))?;
            row = Number(f64::from(u.int(Number(f64::from(
                u.int(Number((u.number(i)) / (u.number(across)))),
            )))));
            in_row = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "min",
                &[
                    across,
                    Number(
                        (u.number(u.get(this, "total")?)) - ((u.number(row)) * (u.number(across))),
                    ),
                ],
            )?)));
            u.set(
                cell,
                "x",
                u.plus(
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (((u.number(across)) - (u.number(in_row))) * (u.number(pitch))) / (2.0),
                        )],
                    )?,
                    Number(((u.number(i)) % (u.number(across))) * (u.number(pitch))),
                ),
            )?;
            u.set(
                cell,
                "y",
                Number((u.number(row)) * (u.number(u.plus(height, Number(9.0))))),
            )?;
            pixels = u.send(
                u.class("survarium.item.ItemFactory")?,
                "inventoryIcon",
                &[id],
            )?;
            if !pixels.missing() {
                image = u.construct(u.class("Bitmap")?, &[pixels, u.text("auto"), Flag(true)])?;
                u.set(
                    image,
                    "scaleX",
                    u.set(
                        image,
                        "scaleY",
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number((u.number(pitch)) / (u.number(u.get(pixels, "width")?))),
                                Number((u.number(height)) / (u.number(u.get(pixels, "height")?))),
                            ],
                        )?,
                    )?,
                )?;
                u.set(
                    image,
                    "x",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            ((u.number(pitch)) - (u.number(u.get(image, "width")?))) / (2.0),
                        )],
                    )?,
                )?;
                u.set(
                    image,
                    "y",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            ((u.number(height)) - (u.number(u.get(image, "height")?))) / (2.0),
                        )],
                    )?,
                )?;
                if !(u.truth(worn)) {
                    u.set(
                        u.get(image, "transform")?,
                        "colorTransform",
                        u.construct(
                            u.class("ColorTransform")?,
                            &[
                                Number(0.55),
                                Number(0.55),
                                Number(0.55),
                                Number(0.65),
                                Number(48.0),
                                Number(48.0),
                                Number(48.0),
                            ],
                        )?,
                    )?;
                }
                u.send(cell, "addChild", &[image])?;
            }
            u.send(
                u.get(cell, "graphics")?,
                "beginFill",
                &[if u.truth(worn) {
                    Number(10010480.0)
                } else {
                    Number(6449510.0)
                }],
            )?;
            u.send(
                u.get(cell, "graphics")?,
                "drawRect",
                &[
                    Number(5.0),
                    u.plus(height, Number(3.0)),
                    Number((u.number(pitch)) - (10.0)),
                    if u.truth(worn) {
                        Number(2.0)
                    } else {
                        Number(1.0)
                    },
                ],
            )?;
            u.send(u.get(cell, "graphics")?, "endFill", &[])?;
            u.send(strip, "addChild", &[cell])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(strip)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let set = Value::arg(args, 0);
        let worn = Value::arg(args, 1);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_key", u.get(set, "key")?)?;
        u.set(this, "_pieces", u.get(set, "pieces")?)?;
        u.set(this, "_missing", u.send(set, "missing", &[worn])?)?;
        u.set(this, "_lines", u.get(set, "lines")?)?;
        u.set(this, "_skillPoints", u.get(set, "skillPoints")?)?;
        Ok(Undefined)
    }
}

pub mod body_regeneration {
    use super::*;
    pub const BODY_REGENERATION: Panel = Panel {
        name: "survarium.player.BodyRegeneration",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("POOL", Kind::String),
            Field("METABOLISM_MS", Kind::Int),
            Field("MOST_SOONER_S", Kind::Number),
            Method("of", of),
            Method("metabolismSeconds", metabolism_seconds),
        ],
        instance: &[
            Field("baseDelay", Kind::Number),
            Field("baseLimit", Kind::Number),
            Field("baseSeconds", Kind::Number),
            Field("delay", Kind::Number),
            Field("limit", Kind::Number),
            Field("seconds", Kind::Number),
            Field("factor", Kind::Number),
            Read("comparison", get_comparison),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let metabolism_rank = Number(f64::from(u.int(Value::arg(args, 0))));
        let rate = Number(u.number(Value::arg(args, 1)));
        let sooner = Number(u.number(Value::arg(args, 2)));
        let raise = Number(u.number(Value::arg(args, 3)));

        let delay = Number(u.number(u.at(
            u.get(u.class("survarium.data.Regeneration")?, "delay")?,
            u.get(this, "POOL")?,
        )?));
        let speed = Number(u.number(u.at(
            u.get(u.class("survarium.data.Regeneration")?, "speed")?,
            u.get(this, "POOL")?,
        )?));
        let mut limit = Number(u.number(u.at(
            u.get(u.class("survarium.data.Regeneration")?, "limit")?,
            u.get(this, "POOL")?,
        )?));
        if !((((((u.truth(u.builtin(Builtin::IsFinite, &[delay])?))
            && (u.truth(u.builtin(Builtin::IsFinite, &[speed])?)))
            && (u.truth(u.builtin(Builtin::IsFinite, &[limit])?)))
            && (u.compare(delay, Number(0.0), Comparison::GreaterEqual)))
            && (u.compare(speed, Number(0.0), Comparison::Greater)))
            && (u.compare(limit, Number(0.0), Comparison::Greater)))
        {
            return Ok(Null);
        }
        let result = u.construct(u.class("survarium.player.BodyRegeneration")?, &[])?;
        u.set(result, "baseDelay", delay)?;
        u.set(result, "baseLimit", limit)?;
        u.set(
            result,
            "baseSeconds",
            Number((u.number(limit)) / (u.number(speed))),
        )?;
        u.set(result, "factor", rate)?;
        let mut ms = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "floor",
                        &[Number((u.number(delay)) * (1000.0))],
                    )?)) - ((u.number(metabolism_rank))
                        * (u.number(u.get(this, "METABOLISM_MS")?))),
                ),
            ],
        )?));
        let regenerates = Flag(u.compare(
            Number((u.number(speed)) * (u.number(rate))),
            Number(0.0),
            Comparison::Greater,
        ));
        let raised = Number(
            (u.number(u.send(
                u.class("Math")?,
                "max",
                &[Number(0.0), u.plus(Number(1.0), raise)],
            )?)) - (1.0),
        );
        if ((((u.truth(regenerates)) && (u.compare(sooner, Number(0.0), Comparison::LessEqual)))
            && (u.compare(
                sooner,
                Number(-(u.number(u.get(this, "MOST_SOONER_S")?))),
                Comparison::GreaterEqual,
            )))
            && (u.truth(u.builtin(Builtin::IsFinite, &[raised])?)))
            && (u.compare(raised, Number(0.0), Comparison::GreaterEqual))
        {
            ms = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(ms))
                            - (f64::from(u.int(
                                u.plus(Number((-(u.number(sooner))) * (1000.0)), Number(0.5)),
                            ))),
                    ),
                ],
            )?));
            limit = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    limit,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[Number(1.0), u.plus(limit, raised)],
                    )?,
                ],
            )?));
        }
        u.set(result, "delay", Number((u.number(ms)) / (1000.0)))?;
        u.set(result, "limit", limit)?;
        u.set(
            result,
            "seconds",
            if u.truth(regenerates) {
                Number((u.number(limit)) / ((u.number(speed)) * (u.number(rate))))
            } else {
                Number(f64::INFINITY)
            },
        )?;
        Ok(result)
    }

    fn get_comparison(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rate = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(u.get(this, "factor")?)) * (1000.0))],
        )?));
        if (u.compare(rate, Number(1000.0), Comparison::Less))
            || (u.compare(
                u.get(this, "delay")?,
                u.get(this, "baseDelay")?,
                Comparison::Greater,
            ))
        {
            return Ok(Number(f64::from(u.int(Number(-1.0)))));
        }
        Ok(Number(f64::from(u.int(
            if ((u.compare(rate, Number(1000.0), Comparison::Greater))
                || (u.compare(
                    u.get(this, "delay")?,
                    u.get(this, "baseDelay")?,
                    Comparison::Less,
                )))
                || (u.compare(
                    u.get(this, "limit")?,
                    u.get(this, "baseLimit")?,
                    Comparison::Greater,
                ))
            {
                Number(1.0)
            } else {
                Number(0.0)
            },
        ))))
    }

    fn metabolism_seconds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rank = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(
            ((u.number(rank)) * (u.number(u.get(this, "METABOLISM_MS")?))) / (1000.0),
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "POOL", u.text("body"))?;
        u.set(this, "METABOLISM_MS", Number(500.0))?;
        u.set(this, "MOST_SOONER_S", Number(60.0))?;
        Ok(Undefined)
    }
}

pub const I_EFFECT_ROWS: Panel = Panel {
    name: "survarium.player.IEffectRows",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_KIT_STAT: Panel = Panel {
    name: "survarium.player.IKitStat",
    base: "Object",
    interfaces: &["survarium.player.IEffectRows"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod kill_feed_icons {
    use super::*;
    pub const KILL_FEED_ICONS: Panel = Panel {
        name: "survarium.player.KillFeedIcons",
        base: "Object",
        interfaces: &[],
        shared: &[Method("bitmap", bitmap)],
        instance: &[],
        start: None,
        create: None,
    };

    fn bitmap(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let icon = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.compare(icon, Number(0.0), Comparison::Less) {
            return Ok(Null);
        }
        match (|| -> Reply<Option<Value>> {
            Ok(Some(u.cast(
                u.construct(
                    u.cast(
                        u.builtin(
                            Builtin::Definition,
                            &[u.plus(u.text("KillFeedWeapon"), icon)],
                        )?,
                        u.class("Class")?,
                    ),
                    &[],
                )?,
                u.class("BitmapData")?,
            )))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Null)
    }
}

pub mod kit_items {
    use super::*;
    pub const KIT_ITEMS: Panel = Panel {
        name: "survarium.player.KitItems",
        base: "Object",
        interfaces: &[],
        shared: &[Method("fromBlock", from_block)],
        instance: &[
            Field("speed", Kind::Reference),
            Field("weapon", Kind::Reference),
            Field("limit", Kind::Reference),
            Field("stamina", Kind::Reference),
            Field("regeneration", Kind::Reference),
            Field("staminaRegeneration", Kind::Reference),
            Field("regenerationDelay", Kind::Reference),
            Field("regenerationLimit", Kind::Reference),
            Method("listOf", list_of),
        ],
        start: None,
        create: Some(build),
    };

    fn list_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        {
            let case_value = index;
            let choice = if case_value == Number(4.0) {
                0
            } else if case_value == Number(5.0) {
                1
            } else if case_value == Number(19.0) {
                2
            } else if case_value == Number(67.0) {
                3
            } else if case_value == Number(2.0) {
                4
            } else if case_value == Number(3.0) {
                5
            } else if case_value == Number(10.0) {
                6
            } else if case_value == Number(9.0) {
                7
            } else {
                8
            };
            if choice == 0 {
                return u.get(this, "speed");
            }
            if choice <= 1 {
                return u.get(this, "limit");
            }
            if choice <= 3 {
                return u.get(this, "stamina");
            }
            if choice <= 4 {
                return u.get(this, "regeneration");
            }
            if choice <= 5 {
                return u.get(this, "staminaRegeneration");
            }
            if choice <= 6 {
                return u.get(this, "regenerationDelay");
            }
            if choice <= 7 {
                return u.get(this, "regenerationLimit");
            }
        }
        Ok(Null)
    }

    fn from_block(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let entries = Value::arg(args, 0);
        let index67 = args.get(1).copied().unwrap_or(Null);

        let mut entry: Value;
        let mut sum = Number(0.0);
        {
            let iteration_values = entries;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(entry, "inBlock")?))
                    && ((index67.missing())
                        || (u.equals(
                            Flag(u.equals(u.get(entry, "index")?, Number(67.0))),
                            Flag(u.truth(index67)),
                        )))
                {
                    sum = Number(u.number(u.plus(sum, u.get(entry, "value")?)));
                }
            }
        }
        Ok(Number(u.number(sum)))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "speed", u.list(&[]))?;
        u.set(this, "limit", u.list(&[]))?;
        u.set(this, "stamina", u.list(&[]))?;
        u.set(this, "regeneration", u.list(&[]))?;
        u.set(this, "staminaRegeneration", u.list(&[]))?;
        u.set(this, "regenerationDelay", u.list(&[]))?;
        u.set(this, "regenerationLimit", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        Ok(Undefined)
    }
}

pub mod kit_modifiers {
    use super::*;
    pub const KIT_MODIFIERS: Panel = Panel {
        name: "survarium.player.KitModifiers",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("COUNT", Kind::Int),
            Field("TECHNICAL", Kind::Reference),
            Method("packed", packed),
            Method("parse", parse),
        ],
        instance: &[
            Field("_values", Kind::Reference),
            Field("_painkillerRank", Kind::Int),
            Field("_bandagingRank", Kind::Int),
            Field("_metabolismRank", Kind::Int),
            Field("_numbLegsRank", Kind::Int),
            Field("_takeCoverRank", Kind::Int),
            Field("_unflinchingRank", Kind::Int),
            Field("_concentrationRank", Kind::Int),
            Field("_sharpEyeRank", Kind::Int),
            Field("_fleetFootRank", Kind::Int),
            Field("_resistanceRank", Kind::Int),
            Field("_technical", Kind::Reference),
            Method("parseTechnical", parse_technical),
            Method("technicalRank", technical_rank),
            Method("at", at),
            Read("painkillerRank", get_painkiller_rank),
            Read("bandagingRank", get_bandaging_rank),
            Read("metabolismRank", get_metabolism_rank),
            Read("numbLegsRank", get_numb_legs_rank),
            Read("takeCoverRank", get_take_cover_rank),
            Read("unflinchingRank", get_unflinching_rank),
            Read("concentrationRank", get_concentration_rank),
            Read("sharpEyeRank", get_sharp_eye_rank),
            Read("fleetFootRank", get_fleet_foot_rank),
            Read("resistanceRank", get_resistance_rank),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn parse_technical(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let mut radix: Value;
        let mut low = Number(1.0);
        let mut i = Number(0.0);
        while u.compare(
            i,
            Number(
                (u.number(u.path(
                    u.class("survarium.player.KitModifiers")?,
                    &["TECHNICAL", "length"],
                )?)) - (1.0),
            ),
            Comparison::Less,
        ) {
            u.iteration()?;
            low = Number(
                (u.number(low))
                    * (u.number(u.plus(
                        u.at(
                            u.at(
                                u.get(u.class("survarium.player.KitModifiers")?, "TECHNICAL")?,
                                i,
                            )?,
                            Number(1.0),
                        )?,
                        Number(1.0),
                    ))),
            );
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if (!((u.compare(value, Number(-(u.number(low))), Comparison::GreaterEqual))
            && (u.compare(value, low, Comparison::Less))))
            || (!u.equals(value, u.send(u.class("Math")?, "floor", &[value])?))
        {
            return Ok(Undefined);
        }
        let ranks = u.record(&[]);
        u.put(
            ranks,
            Number(444.0),
            if u.compare(value, Number(0.0), Comparison::Less) {
                Number(1.0)
            } else {
                Number(0.0)
            },
        )?;
        let mut rest = Number(
            u.number(if u.compare(value, Number(0.0), Comparison::Less) {
                u.plus(value, low)
            } else {
                value
            }),
        );
        i = Number(0.0);
        while u.compare(
            i,
            Number(
                (u.number(u.path(
                    u.class("survarium.player.KitModifiers")?,
                    &["TECHNICAL", "length"],
                )?)) - (1.0),
            ),
            Comparison::Less,
        ) {
            u.iteration()?;
            radix = Number(f64::from(u.int(u.plus(
                u.at(
                    u.at(
                        u.get(u.class("survarium.player.KitModifiers")?, "TECHNICAL")?,
                        i,
                    )?,
                    Number(1.0),
                )?,
                Number(1.0),
            ))));
            u.put(
                ranks,
                u.at(
                    u.at(
                        u.get(u.class("survarium.player.KitModifiers")?, "TECHNICAL")?,
                        i,
                    )?,
                    Number(0.0),
                )?,
                Number((u.number(rest)) % (u.number(radix))),
            )?;
            rest = Number(u.number(u.send(
                u.class("Math")?,
                "floor",
                &[Number((u.number(rest)) / (u.number(radix)))],
            )?));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if (u.compare(
            u.at(ranks, Number(413.0))?,
            Number(0.0),
            Comparison::Greater,
        )) && (u.compare(
            u.at(ranks, Number(414.0))?,
            Number(0.0),
            Comparison::Greater,
        )) {
            return Ok(Undefined);
        }
        u.set(this, "_technical", ranks)?;
        Ok(Undefined)
    }

    fn technical_rank(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.get(this, "_technical")?, skill)?),
        ))))))
    }

    fn packed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let width = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(
            if ((u.compare(value, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(
                    value,
                    Number(f64::from((1_i32).wrapping_shl(u.int(width) as u32))),
                    Comparison::Less,
                )))
                && (u.equals(value, u.send(u.class("Math")?, "floor", &[value])?))
            {
                Number(f64::from(u.int(value)))
            } else {
                Null
            },
        )
    }

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let mut value: Value;
        if (values.missing()) || (!u.equals(u.get(values, "length")?, u.get(this, "COUNT")?)) {
            return Ok(Null);
        }
        let parsed = u.list(&[]);
        {
            let iteration_values = values;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                value = u.at(iteration_values, key_of)?;
                if (!(u.is(value, u.class("Number")?)))
                    || (!(u.truth(u.builtin(Builtin::IsFinite, &[value])?)))
                {
                    return Ok(Null);
                }
                u.send(parsed, "push", &[Number(u.number(value))])?;
            }
        }
        u.construct(u.class("survarium.player.KitModifiers")?, &[parsed])
    }

    fn at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(u.number(u.at(u.get(this, "_values")?, index)?)))
    }

    fn get_painkiller_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_painkillerRank")?))))
    }

    fn get_bandaging_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_bandagingRank")?))))
    }

    fn get_metabolism_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_metabolismRank")?))))
    }

    fn get_numb_legs_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_numbLegsRank")?))))
    }

    fn get_take_cover_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_takeCoverRank")?))))
    }

    fn get_unflinching_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_unflinchingRank")?))))
    }

    fn get_concentration_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_concentrationRank")?))))
    }

    fn get_sharp_eye_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_sharpEyeRank")?))))
    }

    fn get_fleet_foot_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_fleetFootRank")?))))
    }

    fn get_resistance_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_resistanceRank")?))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COUNT", Number(68.0))?;
        u.set(
            this,
            "TECHNICAL",
            u.list(&[
                u.list(&[Number(401.0), Number(3.0)]),
                u.list(&[Number(402.0), Number(3.0)]),
                u.list(&[Number(403.0), Number(2.0)]),
                u.list(&[Number(404.0), Number(2.0)]),
                u.list(&[Number(411.0), Number(3.0)]),
                u.list(&[Number(412.0), Number(1.0)]),
                u.list(&[Number(413.0), Number(2.0)]),
                u.list(&[Number(414.0), Number(2.0)]),
                u.list(&[Number(422.0), Number(1.0)]),
                u.list(&[Number(423.0), Number(1.0)]),
                u.list(&[Number(431.0), Number(3.0)]),
                u.list(&[Number(432.0), Number(1.0)]),
                u.list(&[Number(433.0), Number(2.0)]),
                u.list(&[Number(441.0), Number(3.0)]),
                u.list(&[Number(442.0), Number(1.0)]),
                u.list(&[Number(443.0), Number(1.0)]),
                u.list(&[Number(444.0), Number(1.0)]),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let mut field: Value;
        u.set(this, "_technical", u.record(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_values", values)?;
        u.send(this, "parseTechnical", &[u.at(values, Number(47.0))?])?;
        let artefact = u.send(
            u.class("survarium.player.KitModifiers")?,
            "packed",
            &[u.at(values, Number(40.0))?, Number(15.0)],
        )?;
        if ((!artefact.missing())
            && (u.compare(
                Number(f64::from(u.int(Number(f64::from(u.int(artefact)))) & 7_i32)),
                Number(5.0),
                Comparison::LessEqual,
            )))
            && (u.compare(
                Number(f64::from(
                    u.int(Number(f64::from(
                        (u.int(Number(f64::from(u.int(artefact))))).wrapping_shr(9_i32 as u32),
                    ))) & 7_i32,
                )),
                Number(6.0),
                Comparison::LessEqual,
            ))
        {
            u.set(
                this,
                "_resistanceRank",
                Number(f64::from(u.int(Number(f64::from(u.int(artefact)))) & 7_i32)),
            )?;
        }
        let medical = u.send(
            u.class("survarium.player.KitModifiers")?,
            "packed",
            &[u.at(values, Number(43.0))?, Number(24.0)],
        )?;
        let combo_field = u.send(
            u.class("survarium.player.KitModifiers")?,
            "packed",
            &[u.at(values, Number(45.0))?, Number(16.0)],
        )?;
        if (medical.missing()) || (combo_field.missing()) {
            return Ok(Undefined);
        }
        let bits = Number(f64::from(u.int(Number(f64::from(u.int(medical))))));
        let combo = Number(f64::from(u.int(Number(f64::from(u.int(combo_field))))));
        {
            let iteration_values = u.list(&[
                u.list(&[Number(0.0), Number(3.0), Number(3.0)]),
                u.list(&[Number(3.0), Number(3.0), Number(2.0)]),
                u.list(&[Number(6.0), Number(3.0), Number(3.0)]),
                u.list(&[Number(9.0), Number(3.0), Number(3.0)]),
                u.list(&[Number(12.0), Number(3.0), Number(3.0)]),
                u.list(&[Number(17.0), Number(3.0), Number(5.0)]),
                u.list(&[Number(21.0), Number(3.0), Number(1.0)]),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                if u.compare(
                    Number(f64::from(
                        u.int(Number(f64::from(
                            (u.int(bits)).wrapping_shr(u.int(u.at(field, Number(0.0))?) as u32),
                        ))) & u.int(Number(
                            (f64::from(
                                (1_i32).wrapping_shl(u.int(u.at(field, Number(1.0))?) as u32),
                            )) - (1.0),
                        )),
                    )),
                    u.at(field, Number(2.0))?,
                    Comparison::Greater,
                ) {
                    return Ok(Undefined);
                }
            }
        }
        {
            let iteration_values = u.list(&[
                u.list(&[Number(0.0), Number(2.0), Number(2.0)]),
                u.list(&[Number(2.0), Number(2.0), Number(2.0)]),
                u.list(&[Number(4.0), Number(3.0), Number(4.0)]),
                u.list(&[Number(7.0), Number(3.0), Number(3.0)]),
                u.list(&[Number(10.0), Number(2.0), Number(3.0)]),
                u.list(&[Number(12.0), Number(2.0), Number(3.0)]),
                u.list(&[Number(14.0), Number(2.0), Number(3.0)]),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                if u.compare(
                    Number(f64::from(
                        u.int(Number(f64::from(
                            (u.int(combo)).wrapping_shr(u.int(u.at(field, Number(0.0))?) as u32),
                        ))) & u.int(Number(
                            (f64::from(
                                (1_i32).wrapping_shl(u.int(u.at(field, Number(1.0))?) as u32),
                            )) - (1.0),
                        )),
                    )),
                    u.at(field, Number(2.0))?,
                    Comparison::Greater,
                ) {
                    return Ok(Undefined);
                }
            }
        }
        u.set(
            this,
            "_painkillerRank",
            Number(f64::from(u.int(bits) & 7_i32)),
        )?;
        u.set(
            this,
            "_bandagingRank",
            Number(f64::from(
                u.int(Number(f64::from((u.int(bits)).wrapping_shr(3_i32 as u32)))) & 7_i32,
            )),
        )?;
        u.set(
            this,
            "_metabolismRank",
            Number(f64::from(
                u.int(Number(f64::from((u.int(bits)).wrapping_shr(6_i32 as u32)))) & 7_i32,
            )),
        )?;
        u.set(
            this,
            "_numbLegsRank",
            Number(f64::from(u.int(combo) & 3_i32)),
        )?;
        u.set(
            this,
            "_takeCoverRank",
            Number(f64::from(
                u.int(Number(f64::from((u.int(combo)).wrapping_shr(2_i32 as u32)))) & 3_i32,
            )),
        )?;
        u.set(
            this,
            "_unflinchingRank",
            Number(f64::from(
                u.int(Number(f64::from((u.int(combo)).wrapping_shr(4_i32 as u32)))) & 7_i32,
            )),
        )?;
        u.set(
            this,
            "_concentrationRank",
            Number(f64::from(
                u.int(Number(f64::from((u.int(combo)).wrapping_shr(7_i32 as u32)))) & 7_i32,
            )),
        )?;
        u.set(
            this,
            "_sharpEyeRank",
            Number(f64::from(
                u.int(Number(f64::from(
                    (u.int(combo)).wrapping_shr(12_i32 as u32),
                ))) & 3_i32,
            )),
        )?;
        u.set(
            this,
            "_fleetFootRank",
            Number(f64::from(
                u.int(Number(f64::from(
                    (u.int(combo)).wrapping_shr(14_i32 as u32),
                ))) & 3_i32,
            )),
        )?;
        Ok(Undefined)
    }
}

pub mod kit_set_bonus {
    use super::*;
    pub const KIT_SET_BONUS: Panel = Panel {
        name: "survarium.player.KitSetBonus",
        base: "Object",
        interfaces: &["survarium.player.IEffectRows"],
        shared: &[Field("ICON", Kind::Number)],
        instance: &[
            Field("_view", Kind::Reference),
            Field("_tip", Kind::Reference),
            Field("_progress", Kind::Reference),
            Field("_mark", Kind::Reference),
            Field("_track", Kind::Reference),
            Method("showWorn", show_worn),
            Read("progress", get_progress),
            Read("title", get_title),
            Read("titleValue", get_title_value),
            Read("titleStyle", get_title_style),
            Method("rows", rows),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show_worn(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let worn = Value::arg(args, 0);
        let step: Value;
        let left: Value;
        let mut i: Value;
        u.set(
            this,
            "_progress",
            u.send(
                u.class("survarium.player.ArmourProgress")?,
                "nearest",
                &[worn],
            )?,
        )?;
        u.set(
            u.get(this, "_view")?,
            "visible",
            Flag(!u.get(this, "_progress")?.missing()),
        )?;
        u.send(u.path(this, &["_track", "graphics"])?, "clear", &[])?;
        if !u.get(this, "_progress")?.missing() {
            u.set(
                u.get(this, "_mark")?,
                "alpha",
                if u.truth(u.path(this, &["_progress", "complete"])?) {
                    Number(1.0)
                } else {
                    Number(0.75)
                },
            )?;
            step = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?))
                        / (u.number(u.path(this, &["_progress", "total"])?)),
                )],
            )?)));
            left = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?))
                        - ((u.number(step)) * (u.number(u.path(this, &["_progress", "total"])?))))
                        / (2.0),
                )],
            )?)));
            i = Number(0.0);
            while u.compare(i, u.path(this, &["_progress", "total"])?, Comparison::Less) {
                u.iteration()?;
                u.send(
                    u.path(this, &["_track", "graphics"])?,
                    "beginFill",
                    &[
                        if u.compare(i, u.path(this, &["_progress", "count"])?, Comparison::Less) {
                            Number(10010480.0)
                        } else {
                            Number(6449510.0)
                        },
                    ],
                )?;
                u.send(
                    u.path(this, &["_track", "graphics"])?,
                    "drawRect",
                    &[
                        u.add(&[left, Number((u.number(i)) * (u.number(step))), Number(1.0)]),
                        Number(
                            (u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?))
                                - (4.0),
                        ),
                        Number((u.number(step)) - (2.0)),
                        Number(3.0),
                    ],
                )?;
                u.send(u.path(this, &["_track", "graphics"])?, "endFill", &[])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        u.send(
            u.get(this, "_tip")?,
            "updateEffects",
            &[if u.truth(u.path(this, &["_view", "visible"])?) {
                this
            } else {
                Null
            }],
        )?;
        Ok(Undefined)
    }

    fn get_progress(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_progress")
    }

    fn get_title(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_armour_set_bonus")],
                )?,
                u.text("   "),
                u.path(this, &["_progress", "fraction"])?,
            ]),
            Kind::String,
        ))
    }

    fn get_title_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.path(this, &["_progress", "fraction"])?, Kind::String))
    }

    fn get_title_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.truth(u.path(this, &["_progress", "complete"])?) {
                u.text("green")
            } else {
                u.text("highlight")
            },
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut line: Value;
        let mut description: Value;

        let properties = u.send(
            u.class("survarium.data.PropertiesDescriptor")?,
            "getPropertiesDescriptor",
            &[u.text("properties")],
        )?;
        let rows = u.list(&[]);
        {
            let iteration_values = if !properties.missing() {
                u.path(this, &["_progress", "lines"])?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                line = u.at(iteration_values, key_of)?;
                description = u.send(
                    properties,
                    "getPropertyDescription",
                    &[u.get(line, "prop")?],
                )?;
                if description.missing() {
                    continue;
                }
                if u.equals(u.get(line, "prop")?, Number(206.0)) {
                    u.send(
                        rows,
                        "push",
                        &[u.record(&[
                            ("icon", u.get(line, "icon")?),
                            ("label", u.get(description, "prop_name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.Util")?,
                                    "styledChar",
                                    &[
                                        u.send(
                                            u.class("survarium.data.LocalizationData")?,
                                            "getName",
                                            &[u.text("st_srp_green_medkit_result")],
                                        )?,
                                        if u.truth(u.path(this, &["_progress", "complete"])?) {
                                            u.text("green")
                                        } else {
                                            u.text("white")
                                        },
                                    ],
                                )?,
                            ),
                        ])],
                    )?;
                    continue;
                }
                u.send(
                    rows,
                    "push",
                    &[u.record(&[
                        ("icon", u.get(line, "icon")?),
                        ("label", u.get(description, "prop_name")?),
                        (
                            "value",
                            u.send(
                                u.class("survarium.Util")?,
                                "styledChar",
                                &[
                                    u.send(
                                        u.class("survarium.item.ModificationRolls")?,
                                        "format",
                                        &[description, u.get(line, "value")?],
                                    )?,
                                    if u.truth(u.path(this, &["_progress", "complete"])?) {
                                        u.send(
                                            u.class("survarium.item.ModificationRolls")?,
                                            "plainStyle",
                                            &[description, u.get(line, "value")?],
                                        )?
                                    } else {
                                        u.text("white")
                                    },
                                ],
                            )?,
                        ),
                    ])],
                )?;
            }
        }
        let points = u.path(this, &["_progress", "skillPoints"])?;
        if !points.missing() {
            u.send(
                rows,
                "push",
                &[u.record(&[
                    ("tree", u.get(points, "tree")?),
                    (
                        "label",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.get(points, "text")?],
                        )?,
                    ),
                    (
                        "value",
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[
                                u.plus(u.text("+"), u.get(points, "points")?),
                                if u.truth(u.path(this, &["_progress", "complete"])?) {
                                    u.text("green")
                                } else {
                                    u.text("white")
                                },
                            ],
                        )?,
                    ),
                ])],
            )?;
        }
        Ok(rows)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ICON", Number(56.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let panel = Value::arg(args, 0);
        let head = Value::arg(args, 1);
        let left = Number(u.number(Value::arg(args, 2)));

        u.set(this, "_view", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            this,
            "_tip",
            u.construct(u.class("survarium.player.WeightTip")?, &[])?,
        )?;
        u.set(
            this,
            "_mark",
            u.construct(
                u.class("Bitmap")?,
                &[
                    u.construct(u.class("SetBonusMark")?, &[])?,
                    u.text("auto"),
                    Flag(true),
                ],
            )?,
        )?;
        u.set(this, "_track", u.construct(u.class("Sprite")?, &[])?)?;
        u.base_init(this, "Object", &[])?;
        let row = u.send(head, "getBounds", &[panel])?;
        u.set(
            u.get(this, "_mark")?,
            "width",
            u.set(
                u.get(this, "_mark")?,
                "height",
                Number(
                    (u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?)) - (8.0),
                ),
            )?,
        )?;
        u.set(u.get(this, "_mark")?, "x", Number(4.0))?;
        u.set(
            u.path(this, &["_mark", "transform"])?,
            "colorTransform",
            u.send(
                u.class("survarium.player.WeightTipRenderer")?,
                "iconTint",
                &[],
            )?,
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?,
                u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?,
            ],
        )?;
        u.send(u.path(this, &["_tip", "graphics"])?, "endFill", &[])?;
        u.send(u.get(this, "_view")?, "addChild", &[u.get(this, "_mark")?])?;
        u.send(u.get(this, "_view")?, "addChild", &[u.get(this, "_track")?])?;
        u.send(u.get(this, "_view")?, "addChild", &[u.get(this, "_tip")?])?;
        u.set(u.get(this, "_view")?, "name", u.text("setBonus"))?;
        u.set(
            u.get(this, "_view")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    left,
                    Number(
                        (((u.number(u.get(row, "left")?)) - (u.number(left)))
                            - (u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?)))
                            / (2.0),
                    ),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "_view")?,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.get(row, "top")?,
                    Number(
                        ((u.number(u.get(row, "height")?))
                            - (u.number(u.get(u.class("survarium.player.KitSetBonus")?, "ICON")?)))
                            / (2.0),
                    ),
                )],
            )?,
        )?;
        u.set(u.get(this, "_view")?, "visible", Flag(false))?;
        let mut cells = head;

        while !u.equals(u.get(cells, "parent")?, panel) {
            u.iteration()?;
            cells = u.get(cells, "parent")?;
        }
        u.send(
            panel,
            "addChildAt",
            &[
                u.get(this, "_view")?,
                u.plus(u.send(panel, "getChildIndex", &[cells])?, Number(1.0)),
            ],
        )?;
        u.send(u.get(this, "_tip")?, "validateNow", &[])?;
        Ok(Undefined)
    }
}

pub mod kit_stat_indicator {
    use super::*;
    pub const KIT_STAT_INDICATOR: Panel = Panel {
        name: "survarium.player.KitStatIndicator",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("WIDGET_X", Kind::Number),
            Field("WIDGET_Y", Kind::Number),
            Field("BOX", Kind::Reference),
            Field("VALUE_SHIFT", Kind::Number),
            Method("boxOf", box_of),
            Method("evenSides", even_sides),
            Method("copy", copy),
        ],
        instance: &[
            Field("_box", Kind::Reference),
            Field("_widget", Kind::Reference),
            Field("_tip", Kind::Reference),
            Field("_weight", Kind::Reference),
            Method("update", update),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn box_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight = Value::arg(args, 0);
        u.construct(
            u.class("Rectangle")?,
            &[
                u.plus(
                    Number((u.number(u.get(weight, "x")?)) - (u.number(u.get(this, "WIDGET_X")?))),
                    u.path(this, &["BOX", "x"])?,
                ),
                u.plus(
                    Number((u.number(u.get(weight, "y")?)) - (u.number(u.get(this, "WIDGET_Y")?))),
                    u.path(this, &["BOX", "y"])?,
                ),
                u.path(this, &["BOX", "width"])?,
                u.path(this, &["BOX", "height"])?,
            ],
        )
    }

    fn even_sides(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let widget = Value::arg(args, 0);
        {
            let target_obj = u.get(widget, "textFieldValue")?;
            u.set(
                target_obj,
                "x",
                u.plus(u.get(target_obj, "x")?, u.get(this, "VALUE_SHIFT")?),
            )?
        };
        Ok(Undefined)
    }

    fn copy(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let like = Value::arg(args, 1);
        let text = u.coerce(Value::arg(args, 2), Kind::String);
        let colour = u.coerce(Value::arg(args, 3), Kind::String);

        u.set(field, "styleSheet", Null)?;
        u.set(field, "embedFonts", u.get(like, "embedFonts")?)?;
        let format = if u.compare(u.get(like, "length")?, Number(0.0), Comparison::Greater) {
            u.send(
                like,
                "getTextFormat",
                &[Number(0.0), u.get(like, "length")?],
            )?
        } else {
            u.get(like, "defaultTextFormat")?
        };
        if !colour.missing() {
            u.set(
                format,
                "color",
                Number(f64::from(u.int(u.plus(
                    u.text("0x"),
                    u.send(colour, "replace", &[u.text("#"), u.text("")])?,
                )) as u32)),
            )?;
        }
        u.set(field, "defaultTextFormat", format)?;
        u.set(field, "text", text)?;
        u.send(field, "setTextFormat", &[format])?;
        Ok(Undefined)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stat = Value::arg(args, 0);

        u.set(u.get(this, "_box")?, "visible", Flag(!stat.missing()))?;
        u.send(u.get(this, "_tip")?, "updateEffects", &[stat])?;
        if stat.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.player.KitStatIndicator")?,
            "copy",
            &[
                u.path(this, &["_widget", "textFieldLabel"])?,
                u.path(this, &["_weight", "textFieldLabel"])?,
                u.get(stat, "label")?,
                Null,
            ],
        )?;
        let style = if !u.get(u.class("MainScene")?, "textStyleSheet")?.missing() {
            u.send(
                u.get(u.class("MainScene")?, "textStyleSheet")?,
                "getStyle",
                &[u.get(stat, "valueStyle")?],
            )?
        } else {
            Null
        };
        u.send(
            u.class("survarium.player.KitStatIndicator")?,
            "copy",
            &[
                u.path(this, &["_widget", "textFieldValue"])?,
                u.path(this, &["_weight", "textFieldValue"])?,
                u.get(stat, "value")?,
                if !style.missing() {
                    u.get(style, "color")?
                } else {
                    Null
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDGET_X", Number(22.45))?;
        u.set(this, "WIDGET_Y", Number(5.0))?;
        u.set(
            this,
            "BOX",
            u.construct(
                u.class("Rectangle")?,
                &[Number(11.0), Number(0.0), Number(155.0), Number(43.0)],
            )?,
        )?;
        u.set(this, "VALUE_SHIFT", Number(-3.4))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let left = Number(u.number(Value::arg(args, 2)));

        u.base_init(this, "Object", &[])?;
        u.set(this, "_weight", weight)?;
        let frame = u.construct(
            u.class("Bitmap")?,
            &[u.construct(u.class("WeightFrame")?, &[])?],
        )?;
        u.set(this, "_box", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "_box")?, "name", name)?;
        u.send(u.get(this, "_box")?, "addChild", &[frame])?;
        u.set(
            this,
            "_widget",
            u.construct(u.class("panel_fla.WeightContainer_44")?, &[])?,
        )?;
        u.set(
            u.get(this, "_widget")?,
            "x",
            u.get(u.class("survarium.player.KitStatIndicator")?, "WIDGET_X")?,
        )?;
        u.set(
            u.get(this, "_widget")?,
            "y",
            u.get(u.class("survarium.player.KitStatIndicator")?, "WIDGET_Y")?,
        )?;
        u.set(
            u.path(this, &["_widget", "progress_indicator"])?,
            "visible",
            Flag(false),
        )?;
        u.send(
            u.class("survarium.player.KitStatIndicator")?,
            "evenSides",
            &[u.get(this, "_widget")?],
        )?;
        u.send(u.get(this, "_box")?, "addChild", &[u.get(this, "_widget")?])?;
        let hover = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            this,
            "_tip",
            u.construct(u.class("survarium.player.WeightTip")?, &[])?,
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "drawRect",
            &[
                u.path(u.class("survarium.player.KitStatIndicator")?, &["BOX", "x"])?,
                u.path(u.class("survarium.player.KitStatIndicator")?, &["BOX", "y"])?,
                u.path(
                    u.class("survarium.player.KitStatIndicator")?,
                    &["BOX", "width"],
                )?,
                u.path(
                    u.class("survarium.player.KitStatIndicator")?,
                    &["BOX", "height"],
                )?,
            ],
        )?;
        u.send(u.path(this, &["_tip", "graphics"])?, "endFill", &[])?;
        u.send(hover, "addChild", &[u.get(this, "_tip")?])?;
        u.send(u.get(this, "_box")?, "addChild", &[hover])?;
        u.set(
            u.get(this, "_box")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(left))
                        - (u.number(
                            u.path(u.class("survarium.player.KitStatIndicator")?, &["BOX", "x"])?,
                        )),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "_box")?,
            "y",
            Number(
                (u.number(u.get(weight, "y")?))
                    - (u.number(u.get(u.class("survarium.player.KitStatIndicator")?, "WIDGET_Y")?)),
            ),
        )?;
        let panel = u.get(weight, "parent")?;
        u.send(
            panel,
            "addChildAt",
            &[
                u.get(this, "_box")?,
                u.send(panel, "getChildIndex", &[weight])?,
            ],
        )?;
        u.send(u.get(this, "_tip")?, "validateNow", &[])?;
        Ok(Undefined)
    }
}

pub mod limit_parts {
    use super::*;
    pub const LIMIT_PARTS: Panel = Panel {
        name: "survarium.player.LimitParts",
        base: "Object",
        interfaces: &[],
        shared: &[Method("parse", parse), Method("kg", kg)],
        instance: &[
            Field("_base", Kind::Number),
            Field("_skills", Kind::Number),
            Field("_packrat", Kind::Number),
            Field("_items", Kind::Reference),
            Method("withItems", with_items),
            Read("total", get_total),
            Method("rows", rows),
        ],
        start: None,
        create: Some(build),
    };

    fn parse(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let base = Number(u.number(Value::arg(args, 0)));
        let skills = Number(u.number(Value::arg(args, 1)));
        let packrat = Number(u.number(Value::arg(args, 2)));
        if ((!(u.truth(u.builtin(Builtin::IsFinite, &[base])?)))
            || (!(u.truth(u.builtin(Builtin::IsFinite, &[skills])?))))
            || (!(u.truth(u.builtin(Builtin::IsFinite, &[packrat])?)))
        {
            return Ok(Null);
        }
        u.construct(
            u.class("survarium.player.LimitParts")?,
            &[base, skills, packrat, u.list(&[])],
        )
    }

    fn with_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        u.construct(
            u.class("survarium.player.LimitParts")?,
            &[
                u.get(this, "_base")?,
                Number(
                    (u.number(u.get(this, "_skills")?))
                        - (u.number(u.send(
                            u.class("survarium.player.KitItems")?,
                            "fromBlock",
                            &[u.get(items, "limit")?],
                        )?)),
                ),
                u.get(this, "_packrat")?,
                u.send(u.get(items, "limit")?, "concat", &[])?,
            ],
        )
    }

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut sum = Number(u.number(u.plus(u.get(this, "_base")?, u.get(this, "_skills")?)));
        {
            let iteration_values = u.get(this, "_items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                sum = Number(u.number(u.plus(sum, u.get(item, "value")?)));
            }
        }
        Ok(Number(u.number(sum)))
    }

    fn kg(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "signed",
                &[value, Number(2.0), u.text("st_srp_unit_kg")],
            )?,
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let sources = u.send(u.get(this, "_items")?, "concat", &[])?;
        if !u.equals(u.get(this, "_skills")?, Number(0.0)) {
            u.send(
                sources,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[Number(209.0)],
                        )?,
                    ),
                    ("value", u.get(this, "_skills")?),
                ])],
            )?;
        }
        let mut result = u.list(&[
            u.record(&[(
                "heading",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("equipment_weight")],
                )?,
            )]),
            u.record(&[
                ("icon", Number(12.0)),
                (
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_weight_base")],
                    )?,
                ),
                (
                    "value",
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "format",
                                &[
                                    u.text("st_srp_unit_kg"),
                                    u.send(
                                        u.class("survarium.Util")?,
                                        "fixed",
                                        &[u.get(this, "_base")?, Number(2.0)],
                                    )?,
                                ],
                            )?,
                            u.text("white"),
                        ],
                    )?,
                ),
            ]),
        ]);
        u.send(
            sources,
            "sortOn",
            &[
                u.text("value"),
                Number(f64::from(
                    u.int(u.get(u.class("Array")?, "NUMERIC")?)
                        | u.int(u.get(u.class("Array")?, "DESCENDING")?),
                )),
            ],
        )?;
        result = u.send(
            result,
            "concat",
            &[u.send(
                u.class("survarium.player.SourceRows")?,
                "rows",
                &[
                    sources,
                    Number(12.0),
                    u.get(u.class("survarium.player.LimitParts")?, "kg")?,
                ],
            )?],
        )?;
        if u.compare(u.get(this, "_packrat")?, Number(0.0), Comparison::Less) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("icon", Number(12.0)),
                    (
                        "label",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[Number(202.0)],
                        )?,
                    ),
                    (
                        "value",
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "format",
                                    &[
                                        u.text("st_srp_weight_penalty"),
                                        u.plus(
                                            u.text("-"),
                                            u.send(
                                                u.class("survarium.Util")?,
                                                "fixed",
                                                &[
                                                    Number(
                                                        (-(u.number(u.get(this, "_packrat")?)))
                                                            * (100.0),
                                                    ),
                                                    Number(1.0),
                                                ],
                                            )?,
                                        ),
                                    ],
                                )?,
                                u.text("green"),
                            ],
                        )?,
                    ),
                ])],
            )?;
        }
        Ok(result)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let base = Number(u.number(Value::arg(args, 0)));
        let skills = Number(u.number(Value::arg(args, 1)));
        let packrat = Number(u.number(Value::arg(args, 2)));
        let items = Value::arg(args, 3);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_base", base)?;
        u.set(this, "_skills", skills)?;
        u.set(this, "_packrat", packrat)?;
        u.set(this, "_items", items)?;
        Ok(Undefined)
    }
}

pub mod local_paper_doll {
    use super::*;
    pub const LOCAL_PAPER_DOLL: Panel = Panel {
        name: "survarium.player.LocalPaperDoll",
        base: "survarium.paperdoll.PaperDollBase",
        interfaces: &["survarium.interfaces.ILocalPaperDoll"],
        shared: &[
            Field("_slotAgreements", Kind::Reference),
            Field("WEAPON_SLOTS", Kind::Int),
            Method("getSlotPair", get_slot_pair),
            Method("pocketUnits", pocket_units),
            Field("SHAKE_MS", Kind::Number),
            Field("SHAKE_PX", Kind::Number),
            Field("SHAKE_SWINGS", Kind::Number),
        ],
        instance: &[
            Field("_inventory", Kind::Reference),
            Field("_shareMode", Kind::Boolean),
            Field("_ammo_indexes", Kind::Reference),
            Field("_ammo1_indexes", Kind::Reference),
            Field("_ammo2_indexes", Kind::Reference),
            Field("_last_slot", Kind::Reference),
            Field("_last_name", Kind::String),
            Field("_slotSearch", Kind::Reference),
            Field("_slots_index", Kind::Reference),
            Field("_ammoControl", Kind::Reference),
            Field("_hoverIndex", Kind::Uint),
            Field("_secondaryEnabled", Kind::Boolean),
            Field("_doubleTwoHanded", Kind::Boolean),
            Field("_contextIndex", Kind::Int),
            Field("_lockedSlot", Kind::Uint),
            Field("_marks", Kind::Reference),
            Field("_weaponLock", Kind::Reference),
            Field("_pocketLock", Kind::Reference),
            Method("pocketOf", pocket_of),
            Write("ammoControl", set_ammo_control),
            Read("ammoControl", get_ammo_control),
            Write("dataProvider", set_data_provider),
            Read("selectedIndex", get_selected_index),
            Field("_linkedHovers", Kind::Reference),
            Method("hoverWeaponsFor", hover_weapons_for),
            Method("hoverItem", hover_item),
            Method("enableSecondWeapon", enable_second_weapon),
            Method(
                "allowSecondaryTwoHandedWeapon",
                allow_secondary_two_handed_weapon,
            ),
            Method("getSlot", get_slot),
            Method("toString", to_string),
            Method("setSlotsRestrictions", set_slots_restrictions),
            Method("registerInventory", register_inventory),
            Method("openSlots", open_slots),
            Method("mayClick", may_click),
            Method("perkSlots", perk_slots),
            Method("onMarkChanged", on_mark_changed),
            Field("_shakenPlace", Kind::Int),
            Field("_shaken", Kind::Reference),
            Field("_shakenX", Kind::Number),
            Field("_shakeAt", Kind::Int),
            Read("shaking", get_shaking),
            Method("onMarkDisplaced", on_mark_displaced),
            Method("onShake", on_shake),
            Read("containerMark", get_container_mark),
            Read("weaponMark", get_weapon_mark),
            Method("secondWeaponOpen", second_weapon_open),
            Method("closeQuickSlot", close_quick_slot),
            Method("handleQuickSlots", handle_quick_slots),
            Method("placeMarks", place_marks),
            Field("_places", Kind::Reference),
            Field("_atPlace", Kind::Reference),
            Method("arrange", arrange),
            Method("takePlaces", take_places),
            Method("quick", quick),
            Method("mark", mark),
            Method("markOf", mark_of),
            Method("onMarkedSlotOver", on_marked_slot_over),
            Method("onMarkedSlotOut", on_marked_slot_out),
            Method("onMarkedSlotClick", on_marked_slot_click),
            Method("hasAgreements", has_agreements),
            Method("selectAgeements", select_ageements),
            Method("deselectAgeements", deselect_ageements),
            Method("clearSelection", clear_selection),
            Method("configSlot", config_slot),
            Method("handleSlotListeners", handle_slot_listeners),
            Method("configUI", config_ui),
            Field("_quickRules", Kind::String),
            Method("updateQuickSlots", update_quick_slots),
            Method("sortAmmo", sort_ammo),
            Method("draw", draw),
            Method("showWeaponLock", show_weapon_lock),
            Method("onMouseItemClick", on_mouse_item_click),
            Method("newItemClick", new_item_click),
            Method("lockSlot", lock_slot),
            Method("onItemUpdated", on_item_updated),
            Method("selectAvailableSlot", select_available_slot),
            Method("updateSelectedSlot", update_selected_slot),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_slot_pair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0))));
        let slot_index = Number(f64::from(u.int(Value::arg(args, 1))));
        if !u.equals(
            u.send(
                u.cast(
                    u.at(
                        u.get(this, "_slotAgreements")?,
                        u.at(
                            u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                            slot_index,
                        )?,
                    )?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[category],
            )?,
            Number(-1.0),
        ) {
            return Ok(Flag(true));
        }
        Ok(Flag(false))
    }

    fn pocket_units(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let size = Number(f64::from(u.int(u.send(
            u.class("survarium.controls.PlayerInfo")?,
            "pocketUnits",
            &[u.get(item, "category")?, u.get(item, "quickSlotItemSize")?],
        )?)));
        Ok(Number(f64::from(u.int(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(u.class("Math")?, "min", &[u.get(item, "value")?, size])?,
            ],
        )?)))))))
    }

    fn pocket_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut i = Number(f64::from(u.int(Number(13.0))));

        while u.compare(i, Number(18.0), Comparison::LessEqual) {
            u.iteration()?;
            if ((u.truth(u.at(u.get(this, "_slots")?, i)?))
                && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "data")?)))
                && (u.equals(
                    u.path(u.at(u.get(this, "_slots")?, i)?, &["data", "dictId"])?,
                    dict_id,
                ))
            {
                return Ok(Number(f64::from(u.int(i))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn set_ammo_control(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_ammoControl", value)?;
        u.send(
            this,
            "addChild",
            &[u.cast(u.get(this, "_ammoControl")?, u.class("DisplayObject")?)],
        )?;
        Ok(Undefined)
    }

    fn get_ammo_control(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_ammoControl")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "survarium.paperdoll.PaperDollBase",
            "dataProvider",
            value,
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "updatePaperDollData",
            &[u.get(this, "_dataProvider")?, u.get(this, "_slots")?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "update",
            &[Null, u.text("paperdoll")],
        )?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.get(this, "_slots_index")?,
            "indexOf",
            &[u.get(this, "_last_name")?],
        )?))))
    }

    fn hover_weapons_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope_dict_id = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(-1.0))),
        ));
        let mut linked: Value;
        let mut index: Value;
        let mut slot: Value;
        {
            let iteration_values = u.get(this, "_linkedHovers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                linked = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if !u.equals(linked, u.get(this, "_hoverIndex")?) {
                    u.send(
                        u.send(this, "getSlotAt", &[linked])?,
                        "hover",
                        &[Flag(false)],
                    )?;
                }
            }
        }
        u.set(this, "_linkedHovers", u.list(&[]))?;
        if u.compare(scope_dict_id, Number(0.0), Comparison::Less) {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.list(&[Number(7.0), Number(10.0)]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                index = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                slot = u.send(this, "getSlotAt", &[index])?;
                if ((!slot.missing()) && (!u.get(slot, "data")?.missing()))
                    && (u.truth(u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "fits",
                        &[
                            Number(f64::from(u.int(u.path(slot, &["data", "dictId"])?))),
                            scope_dict_id,
                        ],
                    )?))
                {
                    u.send(slot, "hover", &[])?;
                    u.send(u.get(this, "_linkedHovers")?, "push", &[index])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn hover_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));

        let mut slot: Value;
        if (!(u.truth(item_id))) && (u.truth(u.get(this, "_hoverIndex")?)) {
            u.send(
                u.send(this, "getSlotAt", &[u.get(this, "_hoverIndex")?])?,
                "hover",
                &[Flag(false)],
            )?;
            u.set(this, "_hoverIndex", Number(0.0))?;
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.path(this, &["_slots", "length"])?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, i)?;
            if ((u.truth(slot)) && (u.truth(u.get(slot, "data")?)))
                && (u.equals(u.path(slot, &["data", "itemId"])?, item_id))
            {
                u.send(slot, "hover", &[])?;
                u.set(this, "_hoverIndex", i)?;
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn enable_second_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_enabled = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_secondaryEnabled", is_enabled)?;
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn allow_secondary_two_handed_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_allowed = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_doubleTwoHanded", is_allowed)?;
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn get_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let find_free = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        let mut category: Value;
        let mut slot: Value;
        let mut fits: Value;
        let mut j: Value;

        if !(u.truth(item)) {
            return Ok(Number(f64::from(u.int(Number(-1.0)))));
        }
        let mut i = Number(0.0);
        let mut taken = Number(f64::from(u.int(Number(-1.0))));

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            category = Number(f64::from(u.int(u.get(item, "category")?) as u32));
            fits = Flag(!u.equals(
                u.send(
                    u.cast(
                        u.at(
                            u.get(
                                u.class("survarium.player.LocalPaperDoll")?,
                                "_slotAgreements",
                            )?,
                            u.get(u.at(u.get(this, "_slots")?, i)?, "name")?,
                        )?,
                        u.class("Array")?,
                    ),
                    "indexOf",
                    &[category],
                )?,
                Number(-1.0),
            ));
            if u.truth(fits) {
                if ((u.equals(category, Number(10.0))) || (u.equals(category, Number(11.0))))
                    || (u.equals(category, Number(24.0)))
                {
                    j = Number(f64::from(u.int(u.send(
                        this,
                        "pocketOf",
                        &[u.get(item, "dictId")?],
                    )?)));
                    if !u.equals(j, Number(-1.0)) {
                        return Ok(Number(f64::from(u.int(j))));
                    }
                    j = Number(f64::from(u.int(Number(13.0))));

                    while u.compare(j, u.path(this, &["_slots", "length"])?, Comparison::Less) {
                        u.iteration()?;
                        if u.truth(find_free) {
                            if (!(u.truth(u.get(u.at(u.get(this, "_slots")?, j)?, "data")?)))
                                || (u.equals(j, u.plus(u.get(this, "_slotsN")?, Number(12.0))))
                            {
                                _ = u.at(u.get(this, "_slots")?, j)?;
                                return Ok(Number(f64::from(u.int(j))));
                            }
                        } else {
                            if !u.get(u.at(u.get(this, "_slots")?, j)?, "data")?.missing() {
                                _ = u.at(u.get(this, "_slots")?, j)?;
                                return Ok(Number(f64::from(u.int(j))));
                            }
                            _ = u.at(u.get(this, "_slots")?, Number(13.0))?;
                            return Ok(Number(f64::from(u.int(Number(13.0)))));
                        }
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    }
                }
                slot = u.at(u.get(this, "_slots")?, i)?;
                if (u.truth(slot)) && (u.truth(u.get(slot, "highlighted")?)) {
                    if !(u.truth(u.get(slot, "data")?)) {
                        return Ok(Number(f64::from(u.int(i))));
                    }
                    if u.equals(taken, Number(-1.0)) {
                        taken = Number(f64::from(u.int(i)));
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(taken))))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[LocalPaperDoll "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn set_slots_restrictions(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let restrictions = Value::arg(args, 0);
        let mut slot_name: Value;

        let mut restriction: Value;
        {
            let iteration_values = u.get(
                u.class("survarium.player.LocalPaperDoll")?,
                "_slotAgreements",
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot_name = u.coerce(key_of, Kind::String);
                u.put(
                    u.get(
                        u.class("survarium.player.LocalPaperDoll")?,
                        "_slotAgreements",
                    )?,
                    slot_name,
                    u.construct(u.class("Array")?, &[])?,
                )?;
            }
        }
        let mut i = Number(0.0);

        while u.compare(i, u.get(restrictions, "length")?, Comparison::Less) {
            u.iteration()?;
            restriction = u.at(restrictions, i)?;
            u.send(
                u.at(
                    u.get(
                        u.class("survarium.player.LocalPaperDoll")?,
                        "_slotAgreements",
                    )?,
                    u.at(
                        u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                        u.get(restriction, "slot_id")?,
                    )?,
                )?,
                "push",
                &[u.get(restriction, "category_id")?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn register_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let inventory = Value::arg(args, 0);
        u.set(this, "_inventory", inventory)?;
        Ok(Undefined)
    }

    fn open_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slots_n = Number(f64::from(u.int(Value::arg(args, 0))));
        let slots_a = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(
            u.get(this, "_ammoControl")?,
            "openSlots",
            &[slots_n, slots_a],
        )?;
        u.base_send(
            this,
            "survarium.paperdoll.PaperDollBase",
            "openSlots",
            &[slots_n, slots_a],
        )?;
        Ok(Undefined)
    }

    fn may_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!(u.truth(u.get(this, "shaking")?))))
    }

    fn perk_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let states = Value::arg(args, 1);
        let ask = Value::arg(args, 2);

        let mut mark: Value;
        let mut before: Value;
        let mut changed = Flag(false);
        let mut perk = Number(0.0);
        while u.compare(perk, u.path(this, &["_marks", "length"])?, Comparison::Less) {
            u.iteration()?;
            mark = u.at(u.get(this, "_marks")?, perk)?;
            before = Number(f64::from(u.int(u.get(mark, "shown")?)));
            u.send(
                mark,
                "told",
                &[kit, Number(f64::from(u.int(u.at(states, perk)?))), ask],
            )?;
            changed = Flag(u.truth({
                let test = changed;
                if u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(u.get(mark, "shown")?, before))
                }
            }));
            perk = Number(f64::from(u.int(Number((u.number(perk)) + 1.0))));
        }
        if u.truth(changed) {
            u.send(this, "invalidate", &[u.text("data")])?;
        }
        Ok(Undefined)
    }

    fn on_mark_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn get_shaking(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                u.get(this, "_shakenPlace")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ));
            if u.truth(test) {
                test
            } else {
                Flag(!u.get(this, "_shaken")?.missing())
            }
        })))
    }

    fn on_mark_displaced(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let slot = u.get(
            u.cast(
                u.get(e, "target")?,
                u.class("survarium.player.PerkSlotMark")?,
            ),
            "closingSlot",
        )?;
        if (slot.missing()) || (u.truth(u.get(this, "shaking")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_shakenPlace",
            u.send(u.get(this, "_atPlace")?, "indexOf", &[slot])?,
        )?;
        if u.compare(u.get(this, "_shakenPlace")?, Number(0.0), Comparison::Less) {
            u.set(this, "_shaken", slot)?;
            u.set(this, "_shakenX", u.get(slot, "x")?)?;
        }
        u.set(this, "_shakeAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onShake")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_shake(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let t = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    ((u.number(u.builtin(Builtin::Time, &[])?))
                        - (u.number(u.get(this, "_shakeAt")?)))
                        / (u.number(
                            u.get(u.class("survarium.player.LocalPaperDoll")?, "SHAKE_MS")?,
                        )),
                ),
            ],
        )?));
        let slot = if u.compare(
            u.get(this, "_shakenPlace")?,
            Number(0.0),
            Comparison::GreaterEqual,
        ) {
            u.at(u.get(this, "_atPlace")?, u.get(this, "_shakenPlace")?)?
        } else {
            u.get(this, "_shaken")?
        };
        let rest = Number(u.number(
            if u.compare(
                u.get(this, "_shakenPlace")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                u.get(
                    u.cast(
                        u.at(u.get(this, "_places")?, u.get(this, "_shakenPlace")?)?,
                        u.class("Point")?,
                    ),
                    "x",
                )?
            } else {
                u.get(this, "_shakenX")?
            },
        ));
        u.set(
            slot,
            "x",
            u.plus(
                rest,
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        ((u.number(
                            u.get(u.class("survarium.player.LocalPaperDoll")?, "SHAKE_PX")?,
                        )) * ((1.0) - (u.number(t))))
                            * (u.number(u.send(
                                u.class("Math")?,
                                "sin",
                                &[Number(
                                    (((u.number(t)) * (u.number(u.get(u.class("Math")?, "PI")?)))
                                        * (2.0))
                                        * (u.number(u.get(
                                            u.class("survarium.player.LocalPaperDoll")?,
                                            "SHAKE_SWINGS",
                                        )?)),
                                )],
                            )?)),
                    )],
                )?,
            ),
        )?;
        if u.compare(t, Number(1.0), Comparison::GreaterEqual) {
            u.set(slot, "x", rest)?;
            u.set(this, "_shakenPlace", Number(-1.0))?;
            u.set(this, "_shaken", Null)?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onShake")?,
                ],
            )?;
            u.send(this, "invalidate", &[u.text("data")])?;
        }
        Ok(Undefined)
    }

    fn get_container_mark(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.at(u.get(this, "_marks")?, Number(0.0))
    }

    fn get_weapon_mark(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.at(u.get(this, "_marks")?, Number(1.0))
    }

    fn second_weapon_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "_secondaryEnabled")?;
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["weaponMark", "shown"])?, Number(2.0)))
            }
        })))
    }

    fn close_quick_slot(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.send(slot, "setData", &[Null])?;
        Ok(Undefined)
    }

    fn handle_quick_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.paperdoll.PaperDollBase",
            "handleQuickSlots",
            &[],
        )?;
        u.send(this, "placeMarks", &[])?;
        Ok(Undefined)
    }

    fn place_marks(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let pockets = Number(f64::from(u.int(u.get(this, "_slotsN")?)));
        let container = Number(f64::from(u.int(u.path(this, &["containerMark", "shown"])?)));
        let weapon = Number(f64::from(u.int(u.path(this, &["weaponMark", "shown"])?)));
        let mut switched_at = Number(f64::from(u.int(Number(-1.0))));
        if u.equals(container, Number(1.0)) {
            switched_at = Number(f64::from(u.int(u.get(this, "_firstContainer")?)));
        } else if u.equals(container, Number(2.0)) {
            switched_at = Number(f64::from(u.int(Number((u.number(pockets)) - (1.0)))));
        }
        let added_at = Number(f64::from(u.int(if u.equals(weapon, Number(1.0)) {
            Number(
                (u.number(pockets))
                    - (u.number(if u.equals(container, Number(2.0)) {
                        Number(2.0)
                    } else {
                        Number(1.0)
                    })),
            )
        } else {
            Number(-1.0)
        })));
        let closed_at = Number(f64::from(u.int(if u.equals(weapon, Number(2.0)) {
            u.get(this, "_shownPlaces")?
        } else {
            Number(-1.0)
        })));
        u.send(this, "arrange", &[closed_at, switched_at])?;
        let switched = u.send(this, "quick", &[switched_at])?;
        u.send(
            this,
            "mark",
            &[
                u.get(this, "containerMark")?,
                switched,
                if u.equals(container, Number(2.0)) {
                    switched
                } else {
                    Null
                },
            ],
        )?;
        let weapon_slot = if u.equals(weapon, Number(2.0)) {
            u.cast(
                u.at(u.get(this, "_slots")?, Number(10.0))?,
                u.class("survarium.interfaces.IPaperDollSlot")?,
            )
        } else {
            Null
        };
        let perk_slot = if u.equals(weapon, Number(1.0)) {
            u.send(this, "quick", &[added_at])?
        } else {
            weapon_slot
        };
        u.send(
            this,
            "mark",
            &[u.get(this, "weaponMark")?, perk_slot, perk_slot],
        )?;
        let closed = u.send(this, "quick", &[closed_at])?;
        if closed.missing() {
            u.send(u.get(this, "_pocketLock")?, "hide", &[])?;
            return Ok(Undefined);
        }
        u.set(closed, "visible", Flag(true))?;
        u.set(closed, "artifact", Flag(false))?;
        u.set(closed, "enabled", Flag(false))?;
        u.set(
            closed,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("filter_items")],
            )?,
        )?;
        u.send(
            u.get(this, "_pocketLock")?,
            "show",
            &[
                this,
                u.cast(closed, u.class("DisplayObject")?),
                u.send(u.get(this, "weaponMark")?, "label", &[])?,
                u.path(this, &["weaponMark", "blockedClicked"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn arrange(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let moved = Number(f64::from(u.int(Value::arg(args, 0))));
        let before = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut slot: Value;
        let mut place: Value;
        if u.get(this, "_places")?.missing() {
            u.send(this, "takePlaces", &[])?;
        }
        let order = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            u.send(order, "push", &[i])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if (((u.compare(moved, Number(0.0), Comparison::GreaterEqual))
            && (u.compare(before, Number(0.0), Comparison::GreaterEqual)))
            && (u.compare(moved, before, Comparison::Greater)))
            && (u.compare(moved, u.get(order, "length")?, Comparison::Less))
        {
            u.send(order, "splice", &[moved, Number(1.0)])?;
            u.send(order, "splice", &[before, Number(0.0), moved])?;
        }
        i = Number(0.0);
        while u.compare(i, u.get(order, "length")?, Comparison::Less) {
            u.iteration()?;
            slot = u.cast(
                u.at(
                    u.get(this, "_slots")?,
                    u.plus(Number(13.0), u.at(order, i)?),
                )?,
                u.class("DisplayObject")?,
            );
            place = u.at(u.get(this, "_places")?, i)?;
            if !u.equals(i, u.get(this, "_shakenPlace")?) {
                u.set(slot, "x", u.get(place, "x")?)?;
            }
            u.set(slot, "y", u.get(place, "y")?)?;
            u.put(u.get(this, "_atPlace")?, i, slot)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn take_places(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut at: Value;
        u.set(this, "_places", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            at = u.cast(
                u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?,
                u.class("DisplayObject")?,
            );
            u.send(
                u.get(this, "_places")?,
                "push",
                &[u.construct(u.class("Point")?, &[u.get(at, "x")?, u.get(at, "y")?])?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn quick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(
            if (u.compare(i, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(i, Number(6.0), Comparison::Less))
            {
                u.cast(
                    u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?,
                    u.class("survarium.interfaces.IPaperDollSlot")?,
                )
            } else {
                Null
            },
        )
    }

    fn mark(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mark = Value::arg(args, 0);
        let slot = Value::arg(args, 1);
        let closing = Value::arg(args, 2);
        u.send(
            mark,
            "closing",
            &[u.cast(closing, u.class("DisplayObject")?), {
                let test = Flag(!closing.missing());
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(closing, "data")?.missing())
                }
            }],
        )?;
        u.send(
            mark,
            "place",
            &[u.cast(slot, u.class("DisplayObject")?), {
                let test = Flag(!slot.missing());
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(slot, "data")?.missing())
                }
            }],
        )?;
        Ok(Undefined)
    }

    fn mark_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let mut mark: Value;
        {
            let iteration_values = u.get(this, "_marks")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                mark = u.at(iteration_values, key_of)?;
                if (!u.get(mark, "slot")?.missing())
                    && (u.equals(u.get(e, "currentTarget")?, u.get(mark, "slot")?))
                {
                    return Ok(mark);
                }
            }
        }
        Ok(Null)
    }

    fn on_marked_slot_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mark = u.send(this, "markOf", &[e])?;
        if !mark.missing() {
            u.send(mark, "hover", &[Flag(true)])?;
        }
        Ok(Undefined)
    }

    fn on_marked_slot_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mark = u.send(this, "markOf", &[e])?;
        if !mark.missing() {
            u.send(mark, "hover", &[Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn on_marked_slot_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mark = u.send(this, "markOf", &[e])?;
        if ((u.truth(u.get(this, "enabled")?))
            && (u.truth(u.send(
                u.class("survarium.player.PerkSlotMark")?,
                "rightClick",
                &[e],
            )?)))
            && (!mark.missing())
        {
            u.send(mark, "slotClicked", &[])?;
        }
        Ok(Undefined)
    }

    fn has_agreements(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Number(0.0));
        }
        let count = Number(f64::from(u.int(u.path(this, &["_slots", "length"])?) as u32));
        let mut filled_count = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;

            if ((u.truth(u.at(
                u.get(
                    u.class("survarium.player.LocalPaperDoll")?,
                    "_slotAgreements",
                )?,
                u.get(u.at(u.get(this, "_slots")?, i)?, "name")?,
            )?)) && (!u.equals(
                u.send(
                    u.cast(
                        u.at(
                            u.get(
                                u.class("survarium.player.LocalPaperDoll")?,
                                "_slotAgreements",
                            )?,
                            u.get(u.at(u.get(this, "_slots")?, i)?, "name")?,
                        )?,
                        u.class("Array")?,
                    ),
                    "indexOf",
                    &[category],
                )?,
                Number(-1.0),
            ))) && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "enabled")?))
            {
                if !(u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "data")?)) {
                    return Ok(Number(f64::from(u.int(Number(1.0)) as u32)));
                }
                filled_count = Number(f64::from(
                    u.int(Number((u.number(filled_count)) + 1.0)) as u32
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(filled_count) as u32)))
    }

    fn select_ageements(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0))));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let one_handed = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let from_slot = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        let _ = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))),
        ));

        let mut is_slot_filled: Value;
        let mut weapon_slot = Null;
        let mut is_weapon: Value;

        let mut is_other_pocket: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        let mut is_same_weapon = Flag(false);
        let count = Number(f64::from(u.int(u.path(this, &["_slots", "length"])?) as u32));
        let mut i = Number(0.0);
        let pocket = Number(f64::from(u.int(u.send(this, "pocketOf", &[dict_id])?)));

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            is_slot_filled = Flag(false);
            if ((u.truth(u.at(
                u.get(
                    u.class("survarium.player.LocalPaperDoll")?,
                    "_slotAgreements",
                )?,
                u.get(u.at(u.get(this, "_slots")?, i)?, "name")?,
            )?)) && (!u.equals(
                u.send(
                    u.cast(
                        u.at(
                            u.get(
                                u.class("survarium.player.LocalPaperDoll")?,
                                "_slotAgreements",
                            )?,
                            u.get(u.at(u.get(this, "_slots")?, i)?, "name")?,
                        )?,
                        u.class("Array")?,
                    ),
                    "indexOf",
                    &[category],
                )?,
                Number(-1.0),
            ))) && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "enabled")?))
            {
                if ((((u.equals(category, Number(9.0))) || (u.equals(category, Number(18.0))))
                    || (u.equals(category, Number(19.0))))
                    || (u.equals(category, Number(20.0))))
                    || (u.equals(category, Number(21.0)))
                {
                    if (u.equals(i, Number(8.0))) || (u.equals(i, Number(9.0))) {
                        weapon_slot = u.at(u.get(this, "_slots")?, Number(7.0))?;
                    } else if (u.equals(i, Number(11.0))) || (u.equals(i, Number(12.0))) {
                        weapon_slot = u.at(u.get(this, "_slots")?, Number(10.0))?;
                    }
                    if u.truth(u.get(this, "_doubleTwoHanded")?) {
                        is_slot_filled = Flag(false);
                    } else {
                        is_slot_filled = Flag(u.truth({
                            let test = {
                                let test =
                                    u.get(u.at(u.get(this, "_slots")?, Number(7.0))?, "data")?;
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(
                                        u.path(
                                            u.at(u.get(this, "_slots")?, Number(7.0))?,
                                            &["data", "oneHanded"],
                                        )?,
                                        Flag(false),
                                    ))
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                {
                                    let test =
                                        u.get(u.at(u.get(this, "_slots")?, Number(10.0))?, "data")?;
                                    if !u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(
                                            u.path(
                                                u.at(u.get(this, "_slots")?, Number(10.0))?,
                                                &["data", "oneHanded"],
                                            )?,
                                            Flag(false),
                                        ))
                                    }
                                }
                            }
                        }));
                    }
                    let _ = ((u.truth(u.get(weapon_slot, "data")?))
                        && (u.truth(u.send(
                            u.class("survarium.item.ItemFactory")?,
                            "getPair",
                            &[dict_id, u.path(weapon_slot, &["data", "dictId"])?],
                        )?)))
                        && ((!(u.truth(is_slot_filled)))
                            || ((u.truth(is_slot_filled)) && (u.truth(one_handed))));
                    u.set(u.at(u.get(this, "_slots")?, i)?, "highlighted", Flag(true))?;
                } else {
                    is_weapon = Flag(u.truth({
                        let test = {
                            let test = {
                                let test = {
                                    let test = {
                                        let test = Flag(u.equals(category, Number(8.0)));
                                        if u.truth(test) {
                                            test
                                        } else {
                                            Flag(u.equals(category, Number(13.0)))
                                        }
                                    };
                                    if u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(category, Number(14.0)))
                                    }
                                };
                                if u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(category, Number(15.0)))
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(category, Number(16.0)))
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(category, Number(17.0)))
                        }
                    }));
                    if (u.truth(is_weapon)) && (!(u.truth(from_slot))) {
                        if u.truth(u.get(this, "_doubleTwoHanded")?) {
                            is_slot_filled = Flag(false);
                        } else {
                            is_slot_filled = Flag(u.truth({
                                let test = {
                                    let test =
                                        u.get(u.at(u.get(this, "_slots")?, Number(7.0))?, "data")?;
                                    if !u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(
                                            u.path(
                                                u.at(u.get(this, "_slots")?, Number(7.0))?,
                                                &["data", "oneHanded"],
                                            )?,
                                            Flag(false),
                                        ))
                                    }
                                };
                                if u.truth(test) {
                                    test
                                } else {
                                    {
                                        let test = u.get(
                                            u.at(u.get(this, "_slots")?, Number(10.0))?,
                                            "data",
                                        )?;
                                        if !u.truth(test) {
                                            test
                                        } else {
                                            Flag(u.equals(
                                                u.path(
                                                    u.at(u.get(this, "_slots")?, Number(10.0))?,
                                                    &["data", "oneHanded"],
                                                )?,
                                                Flag(false),
                                            ))
                                        }
                                    }
                                }
                            }));
                        }
                        is_same_weapon = Flag(u.truth({
                            let test = {
                                let test = {
                                    let test =
                                        u.get(u.at(u.get(this, "_slots")?, Number(7.0))?, "data")?;
                                    if !u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(
                                            u.path(
                                                u.at(u.get(this, "_slots")?, Number(7.0))?,
                                                &["data", "dictId"],
                                            )?,
                                            dict_id,
                                        ))
                                    }
                                };
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(i, Number(10.0)))
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                {
                                    let test = {
                                        let test = u.get(
                                            u.at(u.get(this, "_slots")?, Number(10.0))?,
                                            "data",
                                        )?;
                                        if !u.truth(test) {
                                            test
                                        } else {
                                            Flag(u.equals(
                                                u.path(
                                                    u.at(u.get(this, "_slots")?, Number(10.0))?,
                                                    &["data", "dictId"],
                                                )?,
                                                dict_id,
                                            ))
                                        }
                                    };
                                    if !u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(i, Number(7.0)))
                                    }
                                }
                            }
                        }));
                    }

                    is_other_pocket = Flag(u.truth({
                        let test = {
                            let test = {
                                let test = {
                                    let test = Flag(!(u.truth(from_slot)));
                                    if !u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.compare(i, Number(13.0), Comparison::GreaterEqual))
                                    }
                                };
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(u.compare(i, Number(18.0), Comparison::LessEqual))
                                }
                            };
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(!u.equals(pocket, Number(-1.0)))
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.equals(pocket, i))
                        }
                    }));
                    if (!(u.truth(is_other_pocket)))
                        && ((!(u.truth(is_weapon)))
                            || ((!(u.truth(is_same_weapon)))
                                && ((!(u.truth(is_slot_filled)))
                                    || ((u.truth(is_slot_filled))
                                        && ((u.truth(one_handed))
                                            || ((!u
                                                .get(u.at(u.get(this, "_slots")?, i)?, "data")?
                                                .missing())
                                                && (u.equals(
                                                    u.path(
                                                        u.at(u.get(this, "_slots")?, i)?,
                                                        &["data", "oneHanded"],
                                                    )?,
                                                    Flag(false),
                                                ))))))))
                    {
                        u.set(u.at(u.get(this, "_slots")?, i)?, "highlighted", Flag(true))?;
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn deselect_ageements(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "enabled")?) {
                u.set(u.at(u.get(this, "_slots")?, i)?, "highlighted", Flag(false))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn clear_selection(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_last_slot")?) {
            u.set(u.get(this, "_last_slot")?, "selected", Flag(false))?;
            u.set(this, "_last_name", u.text(""))?;
        }
        Ok(Undefined)
    }

    fn config_slot(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn handle_slot_listeners(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.base_send(
            this,
            "survarium.paperdoll.PaperDollBase",
            "handleSlotListeners",
            &[slot],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onMouseItemClick")?,
            ],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "updateSelectedSlot")?],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[u.text("dropIn"), u.get(this, "updateSelectedSlot")?],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "newItemClick")?],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[u.text("dropIn"), u.get(this, "newItemClick")?],
        )?;
        if (u.truth(u.send(
            u.class("survarium.constants.ProfileSlot")?,
            "isPocket",
            &[u.get(slot, "index")?],
        )?)) || (u.equals(u.get(slot, "index")?, Number(10.0)))
        {
            u.send(
                slot,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onMarkedSlotOver")?,
                ],
            )?;
            u.send(
                slot,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onMarkedSlotOut")?,
                ],
            )?;
            u.send(
                slot,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onMarkedSlotClick")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut mark: Value;

        u.base_send(this, "survarium.paperdoll.PaperDollBase", "configUI", &[])?;
        {
            let iteration_values = u.get(this, "_marks")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                mark = u.at(iteration_values, key_of)?;
                u.send(this, "addChild", &[mark])?;
                u.send(
                    mark,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "CHANGE")?,
                        u.get(this, "onMarkChanged")?,
                    ],
                )?;
                u.send(
                    mark,
                    "addEventListener",
                    &[u.text("perkSlotDisplaced"), u.get(this, "onMarkDisplaced")?],
                )?;
                u.set(mark, "mayClick", u.get(this, "mayClick")?)?;
            }
        }
        u.send(this, "takePlaces", &[])?;
        let ammo_slots = u.list(&[
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn1A1")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn1A2")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn2A1")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn2A2")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn5")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn6")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn7")],
            )?,
            u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotWpn8")],
            )?,
        ]);
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[
                u.send(
                    u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                    "indexOf",
                    &[u.text("slotWpn1")],
                )?,
                ammo_slots,
            ],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[
                u.send(
                    u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                    "indexOf",
                    &[u.text("slotWpn2")],
                )?,
                ammo_slots,
            ],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck1")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck2")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck3")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck4")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck5")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "setSlotTarget",
            &[u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.text("slotQck6")],
            )?],
        )?;
        u.send(
            u.get(this, "_ammoControl")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "updateQuickSlots")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn update_quick_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut inventory_item: Value;

        let mut i = Number(f64::from(u.int(Number(1.0))));
        let rules = u.coerce(
            u.get(
                u.send(u.class("survarium.controls.PlayerInfo")?, "pockets", &[])?,
                "key",
            )?,
            Kind::String,
        );
        let ruled = Flag(!u.equals(rules, u.get(this, "_quickRules")?));
        u.set(this, "_quickRules", rules)?;

        while u.compare(i, Number(7.0), Comparison::Less) {
            u.iteration()?;
            if u.truth(u.get(
                u.at(u.get(this, "_slots")?, u.plus(i, Number(12.0)))?,
                "data",
            )?) {
                item = u.get(
                    u.at(u.get(this, "_slots")?, u.plus(i, Number(12.0)))?,
                    "data",
                )?;
                inventory_item = u.send(
                    u.get(this, "_inventory")?,
                    "getInventoryItem",
                    &[u.get(item, "itemId")?],
                )?;
                if (u.truth(inventory_item))
                    && (!u.equals(u.get(item, "count")?, u.get(inventory_item, "value")?))
                {
                    u.set(item, "count", u.get(inventory_item, "value")?)?;
                    u.send(
                        u.at(u.get(this, "_slots")?, u.plus(i, Number(12.0)))?,
                        "invalidateData",
                        &[],
                    )?;
                } else if u.truth(ruled) {
                    u.send(
                        u.at(u.get(this, "_slots")?, u.plus(i, Number(12.0)))?,
                        "invalidateData",
                        &[],
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn sort_ammo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut weapon: Value;
        let mut j: Value;
        let mut primary_index = Number(f64::from(u.int(Number(-1.0))));
        let mut secondary_index = Number(f64::from(u.int(Number(-1.0))));
        let mut primary_ammo_count = Number(0.0);
        let mut secondary_ammo_count = Number(0.0);
        if !(u.truth(u.get(this, "_dataProvider")?)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "_dataProvider")?, i)?, "slotId")?,
                Number(7.0),
            ) {
                primary_index = Number(f64::from(u.int(i)));
            } else if u.equals(
                u.get(u.at(u.get(this, "_dataProvider")?, i)?, "slotId")?,
                Number(10.0),
            ) {
                secondary_index = Number(f64::from(u.int(i)));
            }
            if (!u.equals(primary_index, Number(-1.0)))
                && (!u.equals(secondary_index, Number(-1.0)))
            {
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let weapon_count: Value = if ((((!u.equals(primary_index, Number(-1.0)))
            && (!u.equals(primary_index, Number(-1.0))))
            && (u.truth(u.at(u.get(this, "_dataProvider")?, primary_index)?)))
            && (u.truth(u.at(u.get(this, "_dataProvider")?, secondary_index)?)))
            && (u.truth(u.send(
                u.class("survarium.item.ItemFactory")?,
                "isSame",
                &[
                    u.get(
                        u.at(u.get(this, "_dataProvider")?, primary_index)?,
                        "dictId",
                    )?,
                    u.get(
                        u.at(u.get(this, "_dataProvider")?, secondary_index)?,
                        "dictId",
                    )?,
                ],
            )?)) {
            Number(f64::from(u.int(Number(1.0)) as u32))
        } else {
            Number(f64::from(u.int(Number(2.0)) as u32))
        };
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if (u.equals(i, primary_index)) || (u.equals(i, secondary_index)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            item = u.at(u.get(this, "_dataProvider")?, i)?;
            if !(u.truth(u.send(
                u.class("survarium.player.LocalPaperDoll")?,
                "getSlotPair",
                &[u.get(item, "category")?, Number(8.0)],
            )?)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            j = Number(0.0);
            while u.compare(j, weapon_count, Comparison::Less) {
                u.iteration()?;
                weapon = if u.equals(j, Number(0.0)) {
                    u.at(u.get(this, "_dataProvider")?, primary_index)?
                } else {
                    u.at(u.get(this, "_dataProvider")?, secondary_index)?
                };
                if !(u.truth(weapon)) {
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    continue;
                }
                if u.truth(weapon)
                    && u.truth(u.send(
                        u.class("survarium.item.ItemFactory")?,
                        "getPair",
                        &[u.get(weapon, "dictId")?, u.get(item, "dictId")?],
                    )?)
                {
                    if u.equals(u.get(item, "value")?, Number(0.0)) {
                        u.set(item, "slotId", Number(999.0))?;
                    } else {
                        u.set(
                            item,
                            "slotId",
                            if u.equals(j, Number(0.0)) {
                                u.at(u.get(this, "_ammo1_indexes")?, primary_ammo_count)?
                            } else {
                                u.at(u.get(this, "_ammo2_indexes")?, secondary_ammo_count)?
                            },
                        )?;
                        if u.equals(j, Number(0.0)) {
                            primary_ammo_count = Number(f64::from(
                                u.int(Number((u.number(primary_ammo_count)) + 1.0)),
                            ));
                        } else {
                            secondary_ammo_count = Number(f64::from(
                                u.int(Number((u.number(secondary_ammo_count)) + 1.0)),
                            ));
                        }
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    continue;
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn draw_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let slot_a = Value::arg(args, 0);
        let slot_b = Value::arg(args, 1);
        if ((u.truth(u.get(slot_a, "data")?)) && (u.truth(u.get(slot_b, "data")?)))
            && (u.truth(u.send(
                u.class("survarium.item.ItemFactory")?,
                "isSame",
                &[
                    u.path(slot_a, &["data", "dictId"])?,
                    u.path(slot_b, &["data", "dictId"])?,
                ],
            )?))
        {
            u.set(u.get(outer, "$this")?, "_shareMode", Flag(true))?;
        } else {
            u.set(u.get(outer, "$this")?, "_shareMode", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let mut slot: Value;
        let is_slot_filled: Value;
        let check_slot: Value;
        let mut i: Value;
        u.base_send(this, "survarium.paperdoll.PaperDollBase", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if !u.get(this, "_dataProvider")?.missing() {
                check_slot = u.bind(scope, draw_callback);
                i = Number(0.0);

                while u.compare(
                    i,
                    u.path(this, &["_ammo_indexes", "length"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    slot = u.at(
                        u.get(this, "_slots")?,
                        u.at(u.get(this, "_ammo_indexes")?, i)?,
                    )?;
                    u.set(slot, "dragEnabled", Flag(false))?;
                    u.set(slot, "mouseEnabled", Flag(false))?;
                    u.set(slot, "mouseChildren", Flag(false))?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
                slot = u.cast(
                    u.send(this, "getChildByName", &[u.text("slotWpn2")])?,
                    u.class("survarium.interfaces.IPaperDollSlot")?,
                );
                u.set(slot, "enabled", {
                    let test = u.send(this, "secondWeaponOpen", &[])?;
                    if !u.truth(test) {
                        test
                    } else {
                        {
                            let test = {
                                let test = u.get(slot, "data")?;
                                if !u.truth(test) {
                                    test
                                } else {
                                    u.path(slot, &["data", "enabled"])?
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                Flag(!(u.truth(u.get(slot, "data")?)))
                            }
                        }
                    }
                })?;
                u.send(
                    this,
                    "showWeaponLock",
                    &[
                        u.cast(slot, u.class("DisplayObject")?),
                        Flag(!(u.truth(u.send(this, "secondWeaponOpen", &[])?))),
                    ],
                )?;
                u.call(
                    check_slot,
                    &[
                        u.send(this, "getChildByName", &[u.text("slotWpn1")])?,
                        u.send(this, "getChildByName", &[u.text("slotWpn2")])?,
                    ],
                )?;
                i = Number(f64::from(u.int(Number(3.0))));

                while u.compare(
                    i,
                    u.path(this, &["_ammo_indexes", "length"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    u.set(
                        u.at(
                            u.get(this, "_slots")?,
                            u.at(u.get(this, "_ammo_indexes")?, i)?,
                        )?,
                        "visible",
                        Flag(!(u.truth(u.get(this, "_shareMode")?))),
                    )?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
            is_slot_filled = Flag(u.truth(if u.truth(u.get(this, "_doubleTwoHanded")?) {
                Flag(false)
            } else {
                {
                    let test = {
                        let test = u.get(u.at(u.get(this, "_slots")?, Number(7.0))?, "data")?;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(
                                !(u.truth(u.path(
                                    u.at(u.get(this, "_slots")?, Number(7.0))?,
                                    &["data", "oneHanded"],
                                )?)),
                            )
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        {
                            let test =
                                u.get(u.at(u.get(this, "_slots")?, Number(10.0))?, "data")?;
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(
                                    !(u.truth(u.path(
                                        u.at(u.get(this, "_slots")?, Number(10.0))?,
                                        &["data", "oneHanded"],
                                    )?)),
                                )
                            }
                        }
                    }
                }
            }));
            u.set(
                u.at(u.get(this, "_slots")?, Number(7.0))?,
                "doubleEnabled",
                Flag(!(u.truth(is_slot_filled))),
            )?;
            u.set(
                u.at(u.get(this, "_slots")?, Number(10.0))?,
                "doubleEnabled",
                Flag(!(u.truth(is_slot_filled))),
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(
                        u.class("survarium.paperdoll.PaperDollBase")?,
                        "PAPERDOLL_UPDATED",
                    )?],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn show_weapon_lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let locked = Flag(u.truth(Value::arg(args, 1)));

        if !(u.truth(locked)) {
            u.send(u.get(this, "_weaponLock")?, "hide", &[])?;
            return Ok(Undefined);
        }
        let text = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_weapon_slot_closed"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_deep_pockets_name")],
                    )?,
                ],
            )?,
            Kind::String,
        );
        let switchable = Flag(u.equals(u.path(this, &["weaponMark", "shown"])?, Number(1.0)));
        u.send(
            u.get(this, "_weaponLock")?,
            "show",
            &[
                this,
                slot,
                if u.truth(switchable) {
                    u.send(u.get(this, "weaponMark")?, "label", &[])?
                } else {
                    text
                },
                if u.truth(switchable) {
                    u.path(this, &["weaponMark", "blockedClicked"])?
                } else {
                    Null
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn on_mouse_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let slot = u.cast(
            u.get(event, "currentTarget")?,
            u.class("survarium.interfaces.IPaperDollSlot")?,
        );
        if ((!(u.truth(slot))) || (u.equals(u.get(slot, "enabled")?, Flag(false))))
            || (!(u.truth(u.get(slot, "data")?)))
        {
            return Ok(Undefined);
        }
        if u.equals(u.get(event, "buttonIdx")?, Number(0.0)) {
            return Ok(Undefined);
        }
        u.set(this, "_contextIndex", u.get(slot, "index")?)?;
        u.send(this, "updateSelectedSlot", &[event])?;
        u.send(
            u.get(this, "_inventory")?,
            "showContextMenu",
            &[u.cast(slot, u.class("scaleform.clik.controls.DragSlot")?)],
        )?;
        Ok(Undefined)
    }

    fn new_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        _ = u.get(event, "target")?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("itemClick"),
                    Flag(true),
                    Flag(false),
                    u.path(event, &["target", "index"])?,
                    Number(-1.0),
                    Number(-1.0),
                    u.cast(
                        u.get(event, "target")?,
                        u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                    ),
                    u.path(event, &["target", "data"])?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn lock_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_locked = Flag(u.truth(Value::arg(args, 0)));
        let locked_slot = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let mut slot: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, i)?;
            if u.truth(slot) {
                if u.truth(is_locked) {
                    u.send(slot, "hideContent", &[Flag(true), Flag(false)])?;
                } else {
                    u.send(slot, "hideContent", &[Flag(false), Flag(false)])?;
                    if u.truth(u.send(slot, "isTemponary", &[])?) {
                        u.send(slot, "reset", &[])?;
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(this, "_lockedSlot", locked_slot)?;
        Ok(Undefined)
    }

    fn on_item_updated(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot_id = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));

        let mut item = Null;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if (u.truth(u.at(u.get(this, "_dataProvider")?, i)?))
                && (u.equals(
                    u.get(u.at(u.get(this, "_dataProvider")?, i)?, "slotId")?,
                    slot_id,
                ))
            {
                item = u.at(u.get(this, "_dataProvider")?, i)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if ((!(u.truth(u.get(this, "_last_slot")?)))
            || (!(u.truth(u.path(this, &["_last_slot", "data"])?))))
            || (!(u.truth(u.path(this, &["_last_slot", "selected"])?)))
        {
            return Ok(Undefined);
        }
        let last_slot_id = Number(f64::from(
            u.int(u.path(this, &["_last_slot", "data", "slotId"])?),
        ));
        if u.equals(last_slot_id, slot_id) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ListEvent")?,
                    &[
                        u.text("itemClick"),
                        Flag(true),
                        Flag(false),
                        last_slot_id,
                        Number(-1.0),
                        Number(-1.0),
                        u.cast(
                            u.get(this, "_last_slot")?,
                            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                        ),
                        item,
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn select_available_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot_index: Value;

        u.set(this, "_last_name", u.text(""))?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_slotSearch", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot_index = Number(f64::from(u.int(u.send(
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                "indexOf",
                &[u.at(u.get(this, "_slotSearch")?, i)?],
            )?)));
            if !u
                .get(u.at(u.get(this, "_slots")?, slot_index)?, "data")?
                .missing()
            {
                if u.truth(u.get(this, "_last_slot")?) {
                    u.set(u.get(this, "_last_slot")?, "selected", Flag(false))?;
                }
                u.set(
                    this,
                    "_last_slot",
                    u.at(u.get(this, "_slots")?, slot_index)?,
                )?;
                u.set(u.get(this, "_last_slot")?, "selected", Flag(true))?;
                u.set(this, "_last_name", u.at(u.get(this, "_slotSearch")?, i)?)?;
                _ = Number(f64::from(u.int(u.send(
                    u.get(this, "_slots_index")?,
                    "indexOf",
                    &[u.get(this, "_last_name")?],
                )?)));
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(
                        u.class("scaleform.clik.events.ListEvent")?,
                        &[
                            u.text("itemClick"),
                            Flag(true),
                            Flag(false),
                            slot_index,
                            Number(-1.0),
                            Number(-1.0),
                            u.cast(
                                u.get(this, "_last_slot")?,
                                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                            ),
                            u.path(this, &["_last_slot", "data"])?,
                        ],
                    )?],
                )?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if (u.equals(u.get(this, "_last_name")?, u.text("")))
            && (u.truth(u.get(this, "_last_slot")?))
        {
            u.set(u.get(this, "_last_slot")?, "selected", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn update_selected_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);

        let list_index: Value;
        let empty_item: Value;
        let slot = u.get(event, "currentTarget")?;
        if !(u.truth(slot)) {
            return Ok(Undefined);
        }
        let slot_name = u.coerce(u.get(slot, "name")?, Kind::String);
        if !u.equals(u.get(this, "_last_name")?, slot_name) {
            list_index = Number(f64::from(u.int(u.send(
                u.get(this, "_slots_index")?,
                "indexOf",
                &[slot_name],
            )?)));
            if ((u.compare(
                list_index,
                u.get(u.class("survarium.player.LocalPaperDoll")?, "WEAPON_SLOTS")?,
                Comparison::Less,
            )) && (!(u.truth(u.get(slot, "data")?))))
                && (!u.equals(u.get(event, "type")?, u.text("dropIn")))
            {
                u.send(
                    u.get(this, "_inventory")?,
                    "selectCategory",
                    &[
                        u.at(
                            u.get(
                                u.class("survarium.player.LocalPaperDoll")?,
                                "_slotAgreements",
                            )?,
                            slot_name,
                        )?,
                        Flag(true),
                    ],
                )?;
                empty_item = u.construct(u.class("survarium.data.ItemData")?, &[])?;
                u.send(this, "clearSelection", &[])?;
                u.send(u.get(this, "_inventory")?, "setPrimaryItem", &[empty_item])?;
                u.set(this, "_last_slot", slot)?;
                u.set(slot, "selected", Flag(true))?;
                return Ok(Undefined);
            }
            u.set(this, "_last_name", slot_name)?;
            if u.truth(u.get(this, "_last_slot")?) {
                u.set(u.get(this, "_last_slot")?, "selected", Flag(false))?;
            }
            u.set(this, "_last_slot", slot)?;
            u.set(slot, "selected", Flag(true))?;
            if (u.truth(slot)) && (!u.equals(u.get(event, "type")?, u.text("dropIn"))) {
                u.send(
                    u.get(this, "_inventory")?,
                    "selectCategory",
                    &[
                        u.at(
                            u.get(
                                u.class("survarium.player.LocalPaperDoll")?,
                                "_slotAgreements",
                            )?,
                            slot_name,
                        )?,
                        Flag(!(u.truth(u.get(slot, "data")?))),
                    ],
                )?;
                if u.truth(u.get(slot, "data")?) {
                    u.send(
                        u.get(this, "_inventory")?,
                        "selectItem",
                        &[u.path(slot, &["data", "itemId"])?],
                    )?;
                }
            }
        } else if (u.truth(slot)) && (!u.equals(u.get(event, "type")?, u.text("dropIn"))) {
            u.send(
                u.get(this, "_inventory")?,
                "selectCategory",
                &[
                    u.at(
                        u.get(
                            u.class("survarium.player.LocalPaperDoll")?,
                            "_slotAgreements",
                        )?,
                        slot_name,
                    )?,
                    Flag(!(u.truth(u.get(slot, "data")?))),
                ],
            )?;
            if u.truth(u.get(slot, "data")?) {
                u.send(
                    u.get(this, "_inventory")?,
                    "selectItem",
                    &[u.path(slot, &["data", "itemId"])?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_slotAgreements",
            u.record(&[
                ("slotHead", u.list(&[Number(1.0)])),
                ("slotMask", u.list(&[Number(2.0)])),
                ("slotBody", u.list(&[Number(3.0)])),
                ("slotBack", u.list(&[Number(7.0)])),
                ("slotLegs", u.list(&[Number(4.0)])),
                ("slotArms", u.list(&[Number(5.0)])),
                ("slotFoot", u.list(&[Number(6.0)])),
                ("slotWpn1", u.list(&[Number(8.0)])),
                ("slotWpn1A1", u.list(&[Number(9.0)])),
                ("slotWpn1A2", u.list(&[Number(9.0)])),
                ("slotWpn2", u.list(&[Number(8.0)])),
                ("slotWpn2A1", u.list(&[Number(9.0)])),
                ("slotWpn2A2", u.list(&[Number(9.0)])),
                ("slotQck1", u.list(&[Number(10.0)])),
                ("slotQck2", u.list(&[Number(10.0)])),
                ("slotQck3", u.list(&[Number(10.0)])),
                ("slotQck4", u.list(&[Number(10.0)])),
                ("slotQck5", u.list(&[Number(10.0)])),
                ("slotQck6", u.list(&[Number(10.0)])),
                ("slotWpn5", u.list(&[Number(9.0)])),
                ("slotWpn6", u.list(&[Number(9.0)])),
                ("slotWpn7", u.list(&[Number(9.0)])),
                ("slotWpn8", u.list(&[Number(9.0)])),
            ]),
        )?;
        u.set(this, "WEAPON_SLOTS", Number(2.0))?;
        u.set(this, "SHAKE_MS", Number(260.0))?;
        u.set(this, "SHAKE_PX", Number(4.0))?;
        u.set(this, "SHAKE_SWINGS", Number(3.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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
            ]),
        )?;
        u.set(
            this,
            "_ammo1_indexes",
            u.list(&[Number(8.0), Number(9.0), Number(11.0)]),
        )?;
        u.set(
            this,
            "_ammo2_indexes",
            u.list(&[Number(12.0), Number(19.0), Number(20.0)]),
        )?;
        u.set(this, "_last_name", u.text("slotWpn1"))?;
        u.set(
            this,
            "_slotSearch",
            u.list(&[
                u.text("slotWpn1"),
                u.text("slotWpn2"),
                u.text("slotHead"),
                u.text("slotMask"),
                u.text("slotBody"),
                u.text("slotBack"),
                u.text("slotLegs"),
                u.text("slotArms"),
                u.text("slotFoot"),
            ]),
        )?;
        u.set(
            this,
            "_slots_index",
            u.list(&[
                u.text("slotWpn1"),
                u.text("slotWpn2"),
                u.text("slotQck1"),
                u.text("slotQck2"),
                u.text("slotQck3"),
                u.text("slotQck4"),
                u.text("slotQck5"),
                u.text("slotQck6"),
            ]),
        )?;
        u.set(this, "_secondaryEnabled", Flag(true))?;
        u.set(this, "_contextIndex", Number(-1.0))?;
        u.set(
            this,
            "_marks",
            u.list(&[
                u.construct(u.class("survarium.player.PerkSlotMark")?, &[Number(0.0)])?,
                u.construct(u.class("survarium.player.PerkSlotMark")?, &[Number(1.0)])?,
            ]),
        )?;
        u.set(
            this,
            "_weaponLock",
            u.construct(u.class("survarium.player.SlotLock")?, &[])?,
        )?;
        u.set(
            this,
            "_pocketLock",
            u.construct(u.class("survarium.player.SlotLock")?, &[])?,
        )?;
        u.set(this, "_linkedHovers", u.list(&[]))?;
        u.set(this, "_shakenPlace", Number(-1.0))?;
        u.set(this, "_shakenX", Number(0.0))?;
        u.set(this, "_atPlace", u.list(&[]))?;
        u.set(this, "_quickRules", u.text(""))?;
        u.base_init(this, "survarium.paperdoll.PaperDollBase", &[])?;
        Ok(Undefined)
    }
}

pub mod local_player_profile {
    use super::*;
    pub const LOCAL_PLAYER_PROFILE: Panel = Panel {
        name: "survarium.player.LocalPlayerProfile",
        base: "survarium.controls.PlayerProfileBase",
        interfaces: &["survarium.interfaces.ILocalPlayerProfile"],
        shared: &[
            Field("me", Kind::Reference),
            Field("PRESETS_FIRST", Kind::Int),
            Field("PRESETS_LAST", Kind::Int),
            Field("PRESET_CHOOSE", Kind::Int),
            Field("PERK_BASE", Kind::Int),
            Field("PERKS_ROW", Kind::String),
            Field("QUICK_KEYS_BASE", Kind::Int),
            Field("QUICK_KEYS_KIT", Kind::Int),
            Field("QUICK_KEYS_ROW", Kind::String),
            Field("SKILL_BUILD_BASE", Kind::Int),
            Field("SKILL_BUILD_ROW", Kind::String),
            Field("SET_RANKS_ROW", Kind::String),
            Field("SET_POINTS_ROW", Kind::String),
            Field("SKILL_ICON_BASE", Kind::Int),
            Field("PERK_SET", Kind::Int),
            Field("PERK_REFUSED", Kind::Int),
            Field("PRESET_COUNT", Kind::Int),
            Field("PRESET_CHOSEN", Kind::Int),
            Field("PRESET_REFUSED", Kind::Int),
            Field("ACTION_MARK", Kind::Int),
            Method("rerollSent", reroll_sent),
            Field("exe", Kind::Reference),
            Field("ITEM_ARGS", Kind::Reference),
            Method("itemCall", item_call),
            Method("itemCallTold", item_call_told),
            Method("sendItemCall", send_item_call),
            Method("sendCall", send_call),
            Method("dropCall", drop_call),
            Field("TITLE_X", Kind::Number),
            Field("TITLE_Y", Kind::Number),
            Field("TITLE_W", Kind::Number),
            Field("TITLE_H", Kind::Number),
            Field("CARET_W", Kind::Number),
            Field("CARET_H", Kind::Number),
            Field("CARET_GAP", Kind::Number),
            Field("TITLE_SIZE", Kind::Int),
            Field("TITLE_TEXT_W", Kind::Number),
            Field("TITLE_TEXT_Y", Kind::Number),
            Field("TITLE_TEXT_H", Kind::Number),
            Field("ROW_H", Kind::Number),
            Field("ROW_SIZE", Kind::Int),
            Field("ROW_PAD", Kind::Number),
            Field("ROW_ICON", Kind::Number),
            Field("ROW_ICON_GAP", Kind::Number),
            Field("HOVER_ALPHA", Kind::Number),
            Field("PRESS_ALPHA", Kind::Number),
            Field("RENAME_GAP", Kind::Number),
            Field("RENAME_H", Kind::Number),
            Field("PRESET_PENDING_MS", Kind::Int),
            Field("USES_KITS", Kind::Int),
            Field("USES_PRESETS", Kind::Int),
            Field("REASONS_FALLBACK_MS", Kind::Int),
            Read("kitsLocked", get_kits_locked),
            Method("bought", bought),
            Method("sell", sell),
            Method("sale", sale),
            Method("sellAll", sell_all),
            Method("technicalRank", technical_rank),
            Method("heldMatchEffects", held_match_effects),
            Field("SET_SOURCE", Kind::Int),
            Method("killIconOf", kill_icon_of),
            Method("propOf", prop_of),
            Method("onlyChanged", only_changed),
            Method("answerTake", answer_take),
            Method("presetsTake", presets_take),
            Field("BLOCK_MAINTENANCE", Kind::Int),
            Field("REASONS", Kind::Reference),
            Method("squadSoldier", squad_soldier),
            Method("mayPlay", may_play),
            Method("mayCreate", may_create),
            Method("reasons", reasons),
            Method("noStop", no_stop),
            Method("reasonTip", reason_tip),
            Method("mayEnter", may_enter),
            Method("inLoadout", in_loadout),
            Method("sellWarning", sell_warning),
            Field("ROMAN", Kind::Reference),
            Method("loadoutMark", loadout_mark),
            Method("lobbyLive", lobby_live),
            Method("reasonsKnown", reasons_known),
            Method("loadoutName", loadout_name),
            Method("stockLoadoutName", stock_loadout_name),
        ],
        instance: &[
            Field("labelText", Kind::Reference),
            Field("btnShowAmmo", Kind::Reference),
            Field("playerWeight", Kind::Reference),
            Field("glassSprite", Kind::Reference),
            Field("checkbox_autobuy", Kind::Reference),
            Field("checkbox_autorepair", Kind::Reference),
            Field("ammoContainer", Kind::Reference),
            Field("_weightIndicator", Kind::Reference),
            Field("_setBonus", Kind::Reference),
            Field("_weightC", Kind::Number),
            Field("_weightM", Kind::Number),
            Field("_weightEffects", Kind::Reference),
            Field("_relocateFunctionRef", Kind::Reference),
            Field("_ammo_share", Kind::Reference),
            Field("_tween", Kind::Reference),
            Field("_playerPaperDoll", Kind::Reference),
            Field("_playerInventory", Kind::Reference),
            Field("_unresolvedItems", Kind::Reference),
            Field("_convertedItems", Kind::Reference),
            Field("_guesses", Kind::Reference),
            Field("_kitDrawn", Kind::String),
            Field("_slotItems", Kind::Reference),
            Field("_slotItemsBefore", Kind::Reference),
            Field("_inventoryShown", Kind::Reference),
            Field("unlockElement", Kind::Reference),
            Field("showMoney", Kind::Reference),
            Field("showSync", Kind::Reference),
            Field("inventoryDrawn", Kind::Reference),
            Field("resetRerollWindow", Kind::Reference),
            Field("_presetTitle", Kind::Reference),
            Field("_presetGlow", Kind::Reference),
            Field("_presetCaret", Kind::Reference),
            Field("_presetList", Kind::Reference),
            Field("_presetRows", Kind::Reference),
            Field("_presetRowOver", Kind::Int),
            Field("_presetRowDown", Kind::Int),
            Field("_presetHover", Kind::Boolean),
            Field("_presetFont", Kind::String),
            Field("_presetBold", Kind::Reference),
            Field("_titleX", Kind::Number),
            Field("_titleCentre", Kind::Number),
            Field("_presets", Kind::Reference),
            Field("_presetAt", Kind::Int),
            Field("_presetsSeen", Kind::Boolean),
            Field("_presetPending", Kind::Int),
            Field("_presetPendingAt", Kind::Int),
            Field("_presetsAskedAt", Kind::Int),
            Field("_presetUses", Kind::Reference),
            Field("_usesServer", Kind::Reference),
            Field("_perks", Kind::Reference),
            Field("_quickKeys", Kind::Reference),
            Field("_perkSwitch", Kind::Reference),
            Field("_perkWait", Kind::Reference),
            Field("_presetsRetry", Kind::Reference),
            Field("_presetsLater", Kind::Reference),
            Field("_blocks", Kind::Int),
            Field("_reasonsKnown", Kind::Boolean),
            Field("_reasonsFallback", Kind::Reference),
            Field("_maintenanceMinutes", Kind::Int),
            Field("_maintenanceWatch", Kind::Reference),
            Field("_presetsLocked", Kind::Boolean),
            Read("height", get_height),
            Read("width", get_width),
            Write("_relocateFunction", set_relocate_function),
            Read("_relocateFunction", get_relocate_function),
            Method("predictMove", predict_move),
            Method("movesGuess", moves_guess),
            Method("asked", asked),
            Method("marked", marked),
            Method("sendHeld", send_held),
            Method("serverItem", server_item),
            Method("drawParts", draw_parts),
            Method("relocate", relocate),
            Read("paperDoll", get_paper_doll),
            Read("btnSetAmmo", get_btn_set_ammo),
            Method("setAmmoShare", set_ammo_share),
            Method("getRelativeData", get_relative_data),
            Write("enabled", set_enabled),
            Write("x", set_x),
            Write("y", set_y),
            Method("get_ammo_share", get_ammo_share),
            Method("registerInventory", register_inventory),
            Method("registerRelocateFunction", register_relocate_function),
            Method("updateWeight", update_weight),
            Field("_kitModifiers", Kind::Reference),
            Method("setKitModifiers", set_kit_modifiers),
            Method("matchEffects", match_effects),
            Method("enableSecondWeapon", enable_second_weapon),
            Method(
                "allowSecondaryTwoHandedWeapon",
                allow_secondary_two_handed_weapon,
            ),
            Method("lock", lock),
            Method("onDrag", on_drag),
            Method("fillEquippedItems", fill_equipped_items),
            Method("showWeight", show_weight),
            Method("wornDicts", worn_dicts),
            Method("kitItems", kit_items),
            Method("refillItem", refill_item),
            Method("setPlayerSpeed", set_player_speed),
            Method("handleUnresolvedItems", handle_unresolved_items),
            Method("handleUnresolvedItem", handle_unresolved_item),
            Method("getItemData", get_item_data),
            Method("fillProfileItems", fill_profile_items),
            Method("fillInventory", fill_inventory),
            Method("fillMoney", fill_money),
            Method("fillInventoryItem", fill_inventory_item),
            Method("showKit", show_kit),
            Method("kitContent", kit_content),
            Method("showUses", show_uses),
            Method("drawKit", draw_kit),
            Method("tellCharacter", tell_character),
            Method("createItem", create_item),
            Method("swapQuickSlots", swap_quick_slots),
            Method("onLocal", on_local),
            Method("init", init),
            Method("onAmmoButtonSwitch", on_ammo_button_switch),
            Method("onAmmoButton", on_ammo_button),
            Method("changeIndexByFilter", change_index_by_filter),
            Method("takeAnswer", take_answer),
            Method("makePresets", make_presets),
            Method("onReasonsFallback", on_reasons_fallback),
            Method("onPresetsRetry", on_presets_retry),
            Method("presetLabel", preset_label),
            Method("presetName", preset_name),
            Method("onLoadoutNames", on_loadout_names),
            Method("renamePreset", rename_preset),
            Method("rowRenameIcon", row_rename_icon),
            Method("presetRenameIcon", preset_rename_icon),
            Method("onPresetRename", on_preset_rename),
            Method("presetDetail", preset_detail),
            Method("presetBuild", preset_build),
            Method("presetGear", preset_gear),
            Method("presetShown", preset_shown),
            Method("showPresetTitle", show_preset_title),
            Method("drawPresetTitle", draw_preset_title),
            Method("onPresetOver", on_preset_over),
            Method("onPresetOut", on_preset_out),
            Method("onPanelPress", on_panel_press),
            Method("choosePresetAt", choose_preset_at),
            Method("openPresetList", open_preset_list),
            Method("rowText", row_text),
            Method("fillPresetRows", fill_preset_rows),
            Method("drawPresetRow", draw_preset_row),
            Method("presetRowOf", preset_row_of),
            Method("onPresetRowOver", on_preset_row_over),
            Method("onPresetRowOut", on_preset_row_out),
            Method("onPresetRowDown", on_preset_row_down),
            Method("onPresetRowUp", on_preset_row_up),
            Method("redrawPresetRows", redraw_preset_rows),
            Method("onPresetListPress", on_preset_list_press),
            Method("closePresetList", close_preset_list),
            Method("onPresetsGone", on_presets_gone),
            Method("onPresetRow", on_preset_row),
            Method("choosePreset", choose_preset),
            Method("lockPresets", lock_presets),
            Method("askPresets", ask_presets),
            Method("watchMaintenance", watch_maintenance),
            Method("onMaintenanceWatch", on_maintenance_watch),
            Method("onPresetsLater", on_presets_later),
            Method("askSkillBuild", ask_skill_build),
            Method("askSkillIcon", ask_skill_icon),
            Method("askServer", ask_server),
            Method("perkStep", perk_step),
            Read("perkSwitch", get_perk_switch),
            Method("sendPerk", send_perk),
            Method("takePerks", take_perks),
            Method("takeQuickKeys", take_quick_keys),
            Method("tellQuickKeys", tell_quick_keys),
            Method("quickKeysAsker", quick_keys_asker),
            Method("tellPerkSlots", tell_perk_slots),
            Method("perkKit", perk_kit),
            Method("askPerkSlot", ask_perk_slot),
            Method("onPerkWait", on_perk_wait),
            Method("takePresets", take_presets),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn reroll_sent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cost = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let item = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let donor = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let modifier = Value::arg(args, 3);
        let roll: Value;
        let step: Value;
        if !u.get(this, "me")?.missing() {
            roll = u.record(&[
                ("kind", Number(5.0)),
                ("cost", cost),
                ("rollItem", item),
                ("donor", donor),
                ("modifier", modifier),
            ]);
            step = Number(f64::from(u.int(u.send(
                u.path(this, &["me", "_guesses"])?,
                "guess",
                &[roll],
            )?)));
            if u.equals(step, Number(0.0)) {
                u.send(u.get(this, "me")?, "asked", &[roll])?;
            } else if u.equals(step, Number(1.0)) {
                u.send(
                    u.get(this, "me")?,
                    "drawParts",
                    &[
                        u.send(u.class("survarium.data.Guesses")?, "parts", &[roll])?,
                        Flag(false),
                    ],
                )?;
            } else {
                u.send(
                    u.class("survarium.item.RerollPreview")?,
                    "confirmed",
                    &[item],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn item_call(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let args_ = u.list(args.get(1..).unwrap_or_default());
        u.send(this, "sendItemCall", &[name, args_, Null])?;
        Ok(Undefined)
    }

    fn item_call_told(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let told = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let args_ = u.list(args.get(2..).unwrap_or_default());
        u.send(this, "sendItemCall", &[name, args_, told])?;
        Ok(Undefined)
    }

    fn send_item_call(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let args_ = Value::arg(args, 1);
        let told = Value::arg(args, 2);

        let at = u.at(u.get(this, "ITEM_ARGS")?, name)?;
        if at.missing() {
            return Err(Fault::Rejected);
        }
        if u.truth(u.send(
            u.class("survarium.range.RangeSandbox")?,
            "refuses",
            &[name, args_],
        )?) {
            u.send(
                this,
                "dropCall",
                &[u.record(&[
                    ("kind", Number(6.0)),
                    ("name", name),
                    ("args", args_),
                    ("at", at),
                    ("told", told),
                ])],
            )?;
            return Ok(Undefined);
        }
        let made = u.record(&[
            ("kind", Number(6.0)),
            ("name", name),
            ("args", args_),
            ("at", at),
            ("told", told),
        ]);
        let step = Number(f64::from(u.int(if u.get(this, "me")?.missing() {
            Number(0.0)
        } else {
            u.send(u.path(this, &["me", "_guesses"])?, "guess", &[made])?
        })));
        if u.equals(step, Number(0.0)) {
            u.send(this, "sendCall", &[made])?;
        } else if u.equals(step, Number(1.0)) {
            u.send(u.get(this, "me")?, "drawParts", &[Number(0.0), Flag(false)])?;
        } else {
            u.send(this, "dropCall", &[made])?;
        }
        Ok(Undefined)
    }

    fn send_call(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        if !u.get(made, "told")?.missing() {
            u.send(made, "told", &[Number(0.0)])?;
        }
        u.send(
            u.get(this, "exe")?,
            "apply",
            &[
                Null,
                u.send(
                    u.list(&[u.get(made, "name")?]),
                    "concat",
                    &[u.get(made, "args")?],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn drop_call(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        if !u.get(made, "told")?.missing() {
            u.send(made, "told", &[Number(2.0)])?;
        }
        Ok(Undefined)
    }

    fn get_kits_locked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "me")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["me", "_presetsLocked"])?
            }
        })))
    }

    fn get_height(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(902.0))
    }

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(580.0))
    }

    fn set_relocate_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_relocateFunctionRef", value)?;
        Ok(Undefined)
    }

    fn get_relocate_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if u.get(this, "_relocateFunctionRef")?.missing() {
            Null
        } else {
            u.get(this, "predictMove")?
        })
    }

    fn predict_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let moves = Value::arg(args, 0);

        if u.truth(u.send(
            u.class("survarium.range.RangeSandbox")?,
            "refuses",
            &[u.text("relocate_item"), moves],
        )?) {
            return Ok(Flag(false));
        }
        let made = u.send(this, "movesGuess", &[moves])?;
        let step = Number(f64::from(u.int(if made.missing() {
            Number(0.0)
        } else {
            u.send(u.get(this, "_guesses")?, "guess", &[made])?
        })));
        if u.equals(step, Number(2.0)) {
            return Ok(Flag(false));
        }
        if u.equals(step, Number(1.0)) {
            u.send(
                this,
                "drawParts",
                &[
                    u.send(u.class("survarium.data.Guesses")?, "parts", &[made])?,
                    Flag(false),
                ],
            )?;
            return Ok(Flag(true));
        }
        let send = u.get(this, "_relocateFunctionRef")?;
        let result = u.call(send, &[moves])?;
        if !made.missing() {
            u.send(this, "asked", &[made])?;
        }
        Ok(result)
    }

    fn moves_guess(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let moves = Value::arg(args, 0);

        let mut move_: Value;
        let mut item: Value;
        if (moves.missing()) || (u.equals(u.get(moves, "length")?, Number(0.0))) {
            return Ok(Null);
        }
        let kit = u.send(u.get(this, "_guesses")?, "shown", &[Number(1.0)])?;
        let mut shown = Flag(!kit.missing());
        let mut held = Flag(false);
        {
            let iteration_values = moves;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                move_ = u.at(iteration_values, key_of)?;
                item = u.send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[Number(f64::from(u.int(u.get(move_, "id")?) as u32))],
                )?;
                held = Flag(u.truth({
                    let test = held;
                    if u.truth(test) {
                        test
                    } else {
                        u.send(
                            u.class("survarium.data.Guesses")?,
                            "guessedId",
                            &[Number(f64::from(u.int(u.get(move_, "id")?) as u32))],
                        )?
                    }
                }));
                if (((item.missing()) || (u.truth(u.get(item, "isStack")?))) || (!(u.truth(shown))))
                    || (u
                        .send(
                            u.class("survarium.data.Relocation")?,
                            "placed",
                            &[kit, move_],
                        )?
                        .missing())
                {
                    shown = Flag(false);
                }
            }
        }
        if u.truth(shown) {
            return Ok(u.record(&[("kind", Number(1.0)), ("moves", moves)]));
        }
        Ok(if u.truth(held) {
            u.record(&[("kind", Number(2.0)), ("moves", moves)])
        } else {
            Null
        })
    }

    fn asked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        u.send(this, "marked", &[made])?;
        u.send(
            this,
            "drawParts",
            &[
                u.send(u.class("survarium.data.Guesses")?, "parts", &[made])?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn marked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        u.send(
            this,
            "askServer",
            &[u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "ACTION_MARK",
            )?],
        )?;
        if !u.get(this, "unlockElement")?.missing() {
            if u.equals(u.get(made, "kind")?, Number(4.0)) {
                u.send(this, "unlockElement", &[Number(2.0)])?;
            } else if u.equals(u.get(made, "kind")?, Number(3.0)) {
                u.send(this, "unlockElement", &[Number(1.0)])?;
            }
            if ((u.equals(u.get(made, "kind")?, Number(1.0)))
                || (u.equals(u.get(made, "kind")?, Number(2.0))))
                || ((u.equals(u.get(made, "kind")?, Number(3.0)))
                    && (!u.equals(u.get(made, "slot")?, Number(100.0))))
            {
                u.send(this, "unlockElement", &[Number(0.0)])?;
            }
        }
        Ok(Undefined)
    }

    fn send_held(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        let send: Value;
        if u.equals(u.get(made, "kind")?, Number(6.0)) {
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "sendCall",
                &[made],
            )?;
            return Ok(Undefined);
        }
        if u.equals(u.get(made, "kind")?, Number(4.0)) {
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "exe",
                &[
                    u.text("sell_ok_clicked"),
                    u.get(made, "id")?,
                    u.get(made, "steps")?,
                ],
            )?;
        } else if !u.equals(u.get(made, "kind")?, Number(5.0)) {
            send = u.get(this, "_relocateFunctionRef")?;
            u.call(send, &[u.get(made, "moves")?])?;
        }
        u.send(this, "asked", &[made])?;
        Ok(Undefined)
    }

    fn bought(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);

        let slot = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(data, "targetSlot")?) as u32))) as u32,
        ));
        let steps = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(data, "count")?) as u32))) as u32,
        ));
        if (((((u.get(this, "me")?.missing()) || (u.equals(steps, Number(0.0))))
            || (u.get(data, "price")?.missing()))
            || (!u.get(data, "sell")?.missing()))
            || (u.equals(
                Number(f64::from(u.int(u.get(data, "sourceSlot")?) as u32)),
                Number(300.0),
            )))
            || ((!u.equals(slot, Number(100.0))) && (u.truth(u.get(data, "is_stack")?)))
        {
            return Ok(Null);
        }
        let ids = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            if u.truth(u.get(data, "is_stack")?) {
                Number(1.0)
            } else {
                steps
            },
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                ids,
                "push",
                &[u.send(u.class("survarium.data.Guesses")?, "newId", &[])?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let made = u.record(&[
            ("kind", Number(3.0)),
            (
                "dictId",
                Number(f64::from(u.int(u.get(data, "uid")?) as u32)),
            ),
            ("steps", steps),
            (
                "units",
                if u.truth(u.get(data, "is_stack")?) {
                    Number(
                        (u.number(steps))
                            * (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    Number(1.0),
                                    Number(f64::from(u.int(u.get(data, "clip_size")?) as u32)),
                                ],
                            )?)),
                    )
                } else {
                    Number(0.0)
                },
            ),
            (
                "cost",
                Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(steps)) * (u.number(u.get(data, "price")?)),
                    )],
                )?) as u32)),
            ),
            ("seller", Number(f64::from(u.int(u.get(data, "seller")?)))),
            ("slot", slot),
            ("kit", u.path(this, &["me", "profileId"])?),
            ("ids", ids),
        ]);
        u.send(u.path(this, &["me", "_guesses"])?, "guess", &[made])?;
        u.send(u.get(this, "me")?, "asked", &[made])?;
        Ok(ids)
    }

    fn sell(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let steps = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let price = Number(u.number(Value::arg(args, 2)));
        let is_stack = Flag(u.truth(Value::arg(args, 3)));
        let clip = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        u.send(
            this,
            "sellAll",
            &[u.list(&[u.send(this, "sale", &[id, steps, price, is_stack, clip])?])],
        )?;
        Ok(Undefined)
    }

    fn sale(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let steps = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let price = Number(u.number(Value::arg(args, 2)));
        let is_stack = Flag(u.truth(Value::arg(args, 3)));
        let clip = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        Ok(u.record(&[
            ("kind", Number(4.0)),
            ("id", id),
            ("steps", steps),
            (
                "units",
                if u.truth(is_stack) {
                    Number(
                        (u.number(steps))
                            * (u.number(u.send(u.class("Math")?, "max", &[Number(1.0), clip])?)),
                    )
                } else {
                    Number(0.0)
                },
            ),
            (
                "pay",
                Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(steps)) * (u.number(price)))],
                )?) as u32)),
            ),
        ]))
    }

    fn sell_all(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let sales = Value::arg(args, 0);

        let mut made: Value;
        let mut step: Value;
        if u.truth(u.send(
            u.class("survarium.range.RangeSandbox")?,
            "refuses",
            &[u.text("sell_ok_clicked"), sales],
        )?) {
            return Ok(Undefined);
        }
        let mut drawn = Number(0.0);
        {
            let iteration_values = sales;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                made = u.at(iteration_values, key_of)?;
                step = Number(f64::from(u.int(u.send(
                    u.path(this, &["me", "_guesses"])?,
                    "guess",
                    &[made],
                )?)));
                if u.equals(step, Number(0.0)) {
                    u.send(
                        this,
                        "exe",
                        &[
                            u.text("sell_ok_clicked"),
                            u.get(made, "id")?,
                            u.get(made, "steps")?,
                        ],
                    )?;
                    u.send(u.get(this, "me")?, "marked", &[made])?;
                }
                if !u.equals(step, Number(2.0)) {
                    drawn = Number(f64::from(u.int(Number(f64::from(
                        u.int(drawn)
                            | u.int(u.send(
                                u.class("survarium.data.Guesses")?,
                                "parts",
                                &[made],
                            )?),
                    )))));
                }
            }
        }
        if !u.equals(drawn, Number(0.0)) {
            u.send(u.get(this, "me")?, "drawParts", &[drawn, Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn server_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut entry: Value;
        {
            let iteration_values = u.send(u.get(this, "_guesses")?, "latest", &[Number(2.0)])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                if u.equals(Number(f64::from(u.int(u.get(entry, "id")?) as u32)), id) {
                    return Ok(entry);
                }
            }
        }
        Ok(Null)
    }

    fn draw_parts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let parts = Number(f64::from(u.int(Value::arg(args, 0))));
        let from_server = Flag(u.truth(Value::arg(args, 1)));
        let items: Value;
        let silver: Value;
        if !u.get(this, "showSync")?.missing() {
            u.send(
                this,
                "showSync",
                &[Flag(u.compare(
                    u.path(this, &["_guesses", "made"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))],
            )?;
        }
        if !u.equals(Number(f64::from(u.int(parts) & 2_i32)), Number(0.0)) {
            items = u.send(u.get(this, "_guesses")?, "shown", &[Number(2.0)])?;
            if !items.missing() {
                if !(u.truth(u.send(
                    u.class("survarium.data.Guesses")?,
                    "same",
                    &[items, u.get(this, "_inventoryShown")?],
                )?)) {
                    u.set(this, "_inventoryShown", items)?;
                    u.send(
                        u.get(this, "_playerInventory")?,
                        "setupInventoryData",
                        &[u.send(items, "concat", &[])?],
                    )?;
                }
                if !u.get(this, "inventoryDrawn")?.missing() {
                    u.send(this, "inventoryDrawn", &[])?;
                }
            }
        }
        if !u.equals(Number(f64::from(u.int(parts) & 1_i32)), Number(0.0)) {
            u.send(this, "showKit", &[from_server])?;
        }
        if (!u.equals(Number(f64::from(u.int(parts) & 4_i32)), Number(0.0)))
            && (!u.get(this, "showMoney")?.missing())
        {
            silver = u.send(u.get(this, "_guesses")?, "shown", &[Number(4.0)])?;
            if !silver.missing() {
                u.send(
                    this,
                    "showMoney",
                    &[Number(f64::from(u.int(silver) as u32))],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn relocate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let moves = Value::arg(args, 0);
        u.send(this, "predictMove", &[moves])?;
        Ok(Undefined)
    }

    fn get_paper_doll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_playerPaperDoll")
    }

    fn get_btn_set_ammo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(u.get(this, "ammoContainer")?, "btn_apply")
    }

    fn set_ammo_share(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_ammo_share", value)?;
        u.send(
            u.get(this, "_ammo_share")?,
            "registerWeightTextField",
            &[u.path(this, &["playerWeight", "textFieldValue"])?],
        )?;
        Ok(Undefined)
    }

    fn get_relative_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let l: Value;
        let mut j: Value;
        let mut item_data: Value;
        if u.equals(u.get(value, "superCategory")?, Number(5.0)) {
            return Ok(Null);
        }
        let equipped_items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        if u.truth(equipped_items) {
            l = Number(f64::from(u.int(u.get(equipped_items, "length")?) as u32));
            j = Number(0.0);
            while u.compare(j, l, Comparison::Less) {
                u.iteration()?;
                item_data = u.at(equipped_items, j)?;
                if !u.equals(
                    Flag(u.equals(u.get(item_data, "quickSlotItemSize")?, Number(2.0))),
                    Flag(u.equals(u.get(value, "quickSlotItemSize")?, Number(2.0))),
                ) {
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                    continue;
                }
                if (u.equals(u.get(item_data, "category")?, u.get(value, "category")?))
                    || (((u.truth(u.get(item_data, "isWeapon")?))
                        && (u.truth(u.get(value, "isWeapon")?)))
                        && (u.equals(u.get(item_data, "oneHanded")?, u.get(value, "oneHanded")?)))
                {
                    if u.equals(u.get(item_data, "itemId")?, u.get(value, "itemId")?) {
                        return Ok(Null);
                    }
                    return Ok(item_data);
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
        }
        Ok(Null)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "profileItems")?, "enabled", value)?;
        u.set(u.get(this, "btnShowAmmo")?, "enabled", value)?;
        u.send(this, "lockPresets", &[Flag(!(u.truth(value)))])?;
        if (u.truth(u.path(this, &["btnShowAmmo", "selected"])?)) && (u.equals(value, Flag(false)))
        {
            u.send(this, "onAmmoButton", &[])?;
        }
        Ok(Undefined)
    }

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "survarium.controls.PlayerProfileBase",
            "x",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "survarium.controls.PlayerProfileBase",
            "y",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn get_ammo_share(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_ammo_share")
    }

    fn register_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let link = Value::arg(args, 0);
        u.set(
            this,
            "_playerInventory",
            u.cast(link, u.class("survarium.interfaces.IInventoryItemFactory")?),
        )?;
        u.set(this, "_inventory", link)?;
        u.send(
            u.get(this, "_playerPaperDoll")?,
            "registerInventory",
            &[u.get(this, "_playerInventory")?],
        )?;
        Ok(Undefined)
    }

    fn register_relocate_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let link = Value::arg(args, 0);
        u.set(this, "_relocateFunction", link)?;
        Ok(Undefined)
    }

    fn update_weight(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cur = Number(u.number(Value::arg(args, 0)));
        let max = Number(u.number(Value::arg(args, 1)));
        let effects = args.get(2).copied().unwrap_or(Null);
        u.set(this, "_weightC", cur)?;
        u.set(this, "_weightM", max)?;
        u.set(this, "_weightEffects", effects)?;
        if u.get(this, "_weightIndicator")?.missing() {
            u.set(
                this,
                "_weightIndicator",
                u.construct(
                    u.class("survarium.player.WeightIndicator")?,
                    &[
                        u.get(this, "playerWeight")?,
                        Number(
                            (u.number(u.get(this, "width")?))
                                - (u.number(u.get(
                                    u.send(
                                        u.class("survarium.player.KitStatIndicator")?,
                                        "boxOf",
                                        &[u.get(this, "playerWeight")?],
                                    )?,
                                    "right",
                                )?)),
                        ),
                    ],
                )?,
            )?;
        }
        u.send(this, "showWeight", &[])?;
        u.send(
            u.path(this, &["_playerPaperDoll", "ammoControl"])?,
            "update",
            &[Null, u.text("player_profile")],
        )?;
        Ok(Undefined)
    }

    fn set_kit_modifiers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);
        u.set(this, "_kitModifiers", kit)?;
        Ok(Undefined)
    }

    fn technical_rank(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if (u.get(this, "me")?.missing()) || (u.path(this, &["me", "_kitModifiers"])?.missing())
            {
                Number(0.0)
            } else {
                u.send(
                    u.path(this, &["me", "_kitModifiers"])?,
                    "technicalRank",
                    &[skill],
                )?
            },
        ))))
    }

    fn match_effects(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let kit = u.list(&[]);
        let mut i = Number(0.0);
        while (!items.missing()) && (u.compare(i, u.get(items, "length")?, Comparison::Less)) {
            u.iteration()?;
            u.send(kit, "push", &[u.at(items, i)?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.construct(
            u.class("survarium.player.MatchEffects")?,
            &[u.get(this, "_kitModifiers")?, kit],
        )
    }

    fn held_match_effects(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(
            if ((u.truth(u.get(u.class("MainScene")?, "isAlt")?))
                && (!u.get(this, "me")?.missing()))
                && (u.truth(u.send(
                    u.class("survarium.player.MatchEffects")?,
                    "covers",
                    &[item],
                )?))
            {
                u.send(u.get(this, "me")?, "matchEffects", &[])?
            } else {
                Null
            },
        )
    }

    fn enable_second_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.send(
            u.get(this, "_playerPaperDoll")?,
            "enableSecondWeapon",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn allow_secondary_two_handed_weapon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.send(
            u.get(this, "_playerPaperDoll")?,
            "allowSecondaryTwoHandedWeapon",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Flag(u.truth(Value::arg(args, 0)));
        let arg = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.truth(state) {
            u.send(u.get(this, "_playerPaperDoll")?, "lockSlot", &[state, arg])?;
            u.set(u.get(this, "profileItems")?, "enabled", Flag(false))?;
        } else {
            u.send(
                u.get(this, "_playerPaperDoll")?,
                "lockSlot",
                &[state, Number(0.0)],
            )?;
            u.set(u.get(this, "profileItems")?, "enabled", Flag(true))?;
        }
        u.set(
            u.get(this, "_ammo_share")?,
            "enabled",
            Flag(!(u.truth(state))),
        )?;
        u.set(
            u.get(this, "btnShowAmmo")?,
            "enabled",
            Flag(!(u.truth(state))),
        )?;
        u.send(this, "lockPresets", &[state])?;
        Ok(Undefined)
    }

    fn on_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (e.missing()) || (u.get(e, "dragData")?.missing()) {
            return Ok(Undefined);
        }
        if u.equals(u.get(e, "type")?, u.text("dragStart")) {
            u.send(
                u.get(this, "_playerPaperDoll")?,
                "selectAgeements",
                &[
                    u.path(e, &["dragData", "category"])?,
                    u.path(e, &["dragData", "dictId"])?,
                    u.path(e, &["dragData", "oneHanded"])?,
                    Flag(false),
                    u.path(e, &["dragData", "itemId"])?,
                ],
            )?;
        } else {
            u.send(u.get(this, "_playerPaperDoll")?, "deselectAgeements", &[])?;
        }
        Ok(Undefined)
    }

    fn fill_equipped_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let l: Value;
        let mut j: Value;
        let mut item_data: Value;
        let mut item: Value;
        let mut new_value: Value;
        let mut fresh: Value;
        let equipped_items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let mut changed = Flag(false);
        if u.truth(equipped_items) {
            l = Number(f64::from(u.int(u.get(equipped_items, "length")?) as u32));
            j = Number(0.0);
            while u.compare(j, l, Comparison::Less) {
                u.iteration()?;
                item_data = u.at(equipped_items, j)?;
                item = u.send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[u.get(item_data, "itemId")?],
                )?;
                if !(u.truth(item)) {
                } else {
                    new_value = Number(f64::from(u.int(if u.truth(u.get(item, "isStack")?) {
                        u.get(item_data, "value")?
                    } else {
                        u.get(item, "value")?
                    })));
                    if (((!u.equals(u.get(item_data, "stamp")?, u.get(item, "stamp")?))
                        || (!u.equals(u.get(item_data, "value")?, new_value)))
                        || (!u.equals(u.get(item_data, "modifiers")?, u.get(item, "modifiers")?)))
                        || (!u.equals(u.get(item_data, "rank")?, u.get(item, "rank")?))
                    {
                        fresh = u.send(item, "clone", &[])?;
                        u.set(fresh, "value", new_value)?;
                        u.set(fresh, "count", u.get(item_data, "count")?)?;
                        u.set(fresh, "enabled", u.get(item_data, "enabled")?)?;
                        u.set(fresh, "slotId", u.get(item_data, "slotId")?)?;
                        u.set(fresh, "descriptor", u.get(item_data, "descriptor")?)?;
                        u.put(equipped_items, j, fresh)?;
                        u.put(
                            u.get(this, "_slotItems")?,
                            u.get(item_data, "descriptor")?,
                            fresh,
                        )?;
                        changed = Flag(true);
                        u.send(
                            u.get(this, "_playerPaperDoll")?,
                            "onItemUpdated",
                            &[u.get(fresh, "slotId")?],
                        )?;
                    }
                    if (u.truth(item)) && (!(u.truth(u.get(item, "isStack")?))) {
                        u.set(item, "equipped", Flag(true))?;
                    }
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
            if u.truth(changed) {
                u.send(equipped_items, "invalidate", &[])?;
            }
        }
        if !u.get(this, "_weightIndicator")?.missing() {
            u.send(this, "showWeight", &[])?;
        }
        Ok(Undefined)
    }

    fn show_weight(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let kit = u.send(this, "kitItems", &[])?;
        u.send(
            u.get(this, "_weightIndicator")?,
            "update",
            &[
                u.get(this, "_weightC")?,
                u.get(this, "_weightM")?,
                if u.get(this, "_weightEffects")?.missing() {
                    Null
                } else {
                    u.send(u.get(this, "_weightEffects")?, "withItems", &[kit])?
                },
                if u.get(this, "_kitModifiers")?.missing() {
                    Null
                } else {
                    u.send(
                        u.class("survarium.player.RegenerationExplanation")?,
                        "of",
                        &[u.get(this, "_kitModifiers")?, kit],
                    )?
                },
            ],
        )?;
        if u.get(this, "_setBonus")?.missing() {
            u.set(
                this,
                "_setBonus",
                u.construct(
                    u.class("survarium.player.KitSetBonus")?,
                    &[
                        this,
                        u.path(this, &["profileItems", "slotHead"])?,
                        u.get(
                            u.send(
                                u.path(this, &["profileItems", "slotBack"])?,
                                "getBounds",
                                &[this],
                            )?,
                            "left",
                        )?,
                    ],
                )?,
            )?;
        }
        u.send(
            u.get(this, "_setBonus")?,
            "showWorn",
            &[u.send(this, "wornDicts", &[])?],
        )?;
        Ok(Undefined)
    }

    fn worn_dicts(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let dicts = u.list(&[]);
        let mut i = Number(0.0);
        while (!items.missing()) && (u.compare(i, u.get(items, "length")?, Comparison::Less)) {
            u.iteration()?;
            if !u.at(items, i)?.missing() {
                u.send(
                    dicts,
                    "push",
                    &[Number(f64::from(
                        u.int(u.get(u.at(items, i)?, "dictId")?) as u32
                    ))],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(dicts)
    }

    fn kit_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut armour: Value;
        let mut pocket: Value;
        let mut group: Value;
        let mut energy_factor: Value;

        let mut line: Value;
        let mut list: Value;
        let mut source: Value;
        let items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let kit = u.construct(u.class("survarium.player.KitItems")?, &[])?;
        let mut i = Number(0.0);
        while (!items.missing()) && (u.compare(i, u.get(items, "length")?, Comparison::Less)) {
            u.iteration()?;
            item = u.cast(u.at(items, i)?, u.class("survarium.data.ItemData")?);
            if item.missing() {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            armour = Flag(u.truth({
                let test = Flag(u.compare(
                    u.get(item, "slotId")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(u.get(item, "slotId")?, Number(6.0), Comparison::LessEqual))
                }
            }));
            pocket = Flag(u.truth({
                let test = Flag(u.compare(
                    u.get(item, "slotId")?,
                    Number(13.0),
                    Comparison::GreaterEqual,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(u.get(item, "slotId")?, Number(18.0), Comparison::LessEqual))
                }
            }));
            if (u.truth(armour)) || (u.truth(pocket)) {
                group = if u.truth(armour) {
                    u.get(item, "category")?
                } else {
                    Null
                };
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(105.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "speed")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(105.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(106.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "limit")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(106.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(116.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "stamina")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(116.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                energy_factor = Number(u.number(u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "propOf",
                    &[item, Number(189.0)],
                )?));
                if !u.equals(energy_factor, Number(0.0)) {
                    u.send(
                        u.get(kit, "stamina")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            ("value", energy_factor),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                            ("index", Number(67.0)),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(103.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "regeneration")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(103.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(104.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "staminaRegeneration")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(104.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(171.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "regenerationDelay")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(171.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
                if !u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(172.0)],
                    )?,
                    Number(0.0),
                ) {
                    u.send(
                        u.get(kit, "regenerationLimit")?,
                        "push",
                        &[u.record(&[
                            ("name", u.get(item, "name")?),
                            (
                                "value",
                                u.send(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "propOf",
                                    &[item, Number(172.0)],
                                )?,
                            ),
                            ("category", group),
                            ("slot", u.get(item, "slotId")?),
                        ])],
                    )?;
                }
            } else if (u.equals(u.get(item, "slotId")?, Number(7.0)))
                && (!u.equals(
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "propOf",
                        &[item, Number(105.0)],
                    )?,
                    Number(0.0),
                ))
            {
                u.set(
                    kit,
                    "weapon",
                    u.record(&[
                        ("name", u.get(item, "name")?),
                        (
                            "value",
                            u.send(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "propOf",
                                &[item, Number(105.0)],
                            )?,
                        ),
                        ("category", u.get(item, "category")?),
                        (
                            "killIcon",
                            u.send(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "killIconOf",
                                &[item],
                            )?,
                        ),
                    ]),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let set = u.send(
            u.class("survarium.item.ArmourSet")?,
            "whole",
            &[u.send(this, "wornDicts", &[])?],
        )?;
        {
            let iteration_values = if !set.missing() {
                u.get(set, "lines")?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                line = u.at(iteration_values, key_of)?;
                list = u.send(kit, "listOf", &[u.get(line, "index")?])?;
                if list.missing() {
                    continue;
                }
                source = u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_armour_set_bonus")],
                        )?,
                    ),
                    ("value", u.get(line, "add")?),
                    ("category", Null),
                    (
                        "slot",
                        u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "SET_SOURCE",
                        )?,
                    ),
                    ("inBlock", Flag(true)),
                ]);
                if u.equals(u.get(line, "index")?, Number(67.0)) {
                    u.set(source, "index", Number(67.0))?;
                }
                u.send(list, "push", &[source])?;
            }
        }
        u.send(
            u.get(kit, "speed")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "limit")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "stamina")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "regeneration")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "staminaRegeneration")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "regenerationDelay")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        u.send(
            u.get(kit, "regenerationLimit")?,
            "sortOn",
            &[u.text("slot"), u.get(u.class("Array")?, "NUMERIC")?],
        )?;
        Ok(kit)
    }

    fn kill_icon_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let mut prop: Value;
        {
            let iteration_values = u.get(item, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if (u.equals(u.get(prop, "prop_id")?, Number(161.0)))
                    && (u.truth(u.builtin(
                        Builtin::IsFinite,
                        &[u.send(
                            u.class("survarium.item.ModificationRolls")?,
                            "value",
                            &[prop],
                        )?],
                    )?))
                {
                    return Ok(Number(f64::from(u.int(Number(f64::from(u.int(u.send(
                        u.class("survarium.item.ModificationRolls")?,
                        "value",
                        &[prop],
                    )?)))))));
                }
            }
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn prop_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut modifier: Value;
        let mut prop: Value;
        let mut sum = Number(0.0);
        {
            let iteration_values = u.get(item, "modifiers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                modifier = u.at(iteration_values, key_of)?;
                {
                    let iteration_values = u.get(modifier, "props")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        prop = u.at(iteration_values, key_of)?;
                        if (u.equals(u.get(prop, "prop_id")?, prop_id))
                            && (u.truth(u.builtin(
                                Builtin::IsFinite,
                                &[u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?],
                            )?))
                        {
                            sum = Number(u.number(u.plus(
                                sum,
                                u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?,
                            )));
                        }
                    }
                }
            }
        }
        Ok(Number(u.number(sum)))
    }

    fn refill_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut item: Value;
        let current_item_descr: Value;
        let new_item: Value;
        let current_items = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let l = Number(f64::from(u.int(u.get(current_items, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            item = u.at(current_items, i)?;
            if (u.truth(item)) && (u.equals(u.get(item, "itemId")?, value)) {
                current_item_descr = u.send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[value],
                )?;
                new_item = u.send(current_item_descr, "clone", &[])?;
                u.set(
                    new_item,
                    "value",
                    if u.truth(u.get(new_item, "isStack")?) {
                        u.get(item, "value")?
                    } else {
                        u.get(current_item_descr, "value")?
                    },
                )?;
                u.set(new_item, "slotId", u.get(item, "slotId")?)?;
                u.set(new_item, "descriptor", u.get(item, "descriptor")?)?;
                u.set(new_item, "enabled", u.get(item, "enabled")?)?;
                u.put(current_items, i, new_item)?;
                u.put(
                    u.get(this, "_slotItems")?,
                    u.get(item, "descriptor")?,
                    new_item,
                )?;
                u.send(current_items, "invalidate", &[])?;
                u.send(
                    u.get(this, "_playerPaperDoll")?,
                    "onItemUpdated",
                    &[u.get(item, "slotId")?],
                )?;
                u.set(current_item_descr, "equipped", Flag(true))?;
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_player_speed(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn handle_unresolved_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut profile_item_data: Value;
        let mut current_item_descr: Value;
        let mut item: Value;

        let l = Number(f64::from(
            u.int(u.path(this, &["_unresolvedItems", "length"])?) as u32,
        ));
        if !(u.truth(l)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            profile_item_data = u.at(u.get(this, "_unresolvedItems")?, i)?;
            current_item_descr = u.send(
                u.get(this, "_playerInventory")?,
                "getInventoryItem",
                &[u.get(profile_item_data, "itemId")?],
            )?;
            if u.truth(current_item_descr) {
                item = u.send(this, "createItem", &[profile_item_data, current_item_descr])?;
                u.send(u.get(this, "_convertedItems")?, "push", &[item])?;
                u.set(
                    u.get(this, "profileItems")?,
                    "dataProvider",
                    u.construct(
                        u.class("scaleform.clik.data.DataProvider")?,
                        &[u.get(this, "_convertedItems")?],
                    )?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let mut j = Number(0.0);
        while u.compare(
            j,
            u.path(this, &["_convertedItems", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            item = u.send(
                u.get(this, "_playerInventory")?,
                "getInventoryItem",
                &[u.get(u.at(u.get(this, "_convertedItems")?, j)?, "itemId")?],
            )?;
            if (u.truth(item)) && (!(u.truth(u.get(item, "isStack")?))) {
                u.set(item, "equipped", Flag(true))?;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_unresolved_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "_unresolvedItems")?, "push", &[value])?;
        Ok(Undefined)
    }

    fn get_item_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(
            u.get(this, "_playerInventory")?,
            "getInventoryItem",
            &[u.get(value, "itemId")?],
        )
    }

    fn fill_profile_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.send(this, "perkStep", &[Number(1.0), data])?;
        Ok(Undefined)
    }

    fn fill_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        u.send(
            this,
            "drawParts",
            &[
                u.send(u.get(this, "_guesses")?, "server", &[Number(2.0), items])?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn fill_money(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let silver = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            this,
            "drawParts",
            &[
                u.send(u.get(this, "_guesses")?, "server", &[Number(4.0), silver])?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn fill_inventory_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        u.send(u.get(this, "_guesses")?, "serverItem", &[value])?;
        let items = u.send(u.get(this, "_guesses")?, "shown", &[Number(2.0)])?;
        let alone = if items.missing() {
            Null
        } else {
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "onlyChanged",
                &[
                    items,
                    u.get(this, "_inventoryShown")?,
                    Number(f64::from(u.int(u.get(value, "id")?) as u32)),
                ],
            )?
        };
        if (!alone.missing())
            && (!u
                .send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[Number(f64::from(u.int(u.get(value, "id")?) as u32))],
                )?
                .missing())
        {
            u.set(this, "_inventoryShown", items)?;
            return Ok(alone);
        }
        u.send(this, "drawParts", &[Number(2.0), Flag(true)])?;
        Ok(Null)
    }

    fn only_changed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        let drawn = Value::arg(args, 1);
        let id = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        if (drawn.missing()) || (!u.equals(u.get(items, "length")?, u.get(drawn, "length")?)) {
            return Ok(Null);
        }
        let mut found = Null;
        let mut i = Number(0.0);
        while u.compare(i, u.get(items, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.equals(
                Number(f64::from(u.int(u.get(u.at(items, i)?, "id")?) as u32)),
                id,
            )) && (u.equals(
                Number(f64::from(u.int(u.get(u.at(drawn, i)?, "id")?) as u32)),
                id,
            )) {
                found = u.at(items, i)?;
            } else if (u.at(items, i)? != u.at(drawn, i)?)
                && (!(u.truth(u.send(
                    u.class("survarium.data.Guesses")?,
                    "same",
                    &[u.at(items, i)?, u.at(drawn, i)?],
                )?)))
            {
                return Ok(Null);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(found)
    }

    fn show_kit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from_server = Flag(u.truth(Value::arg(args, 0)));

        let data = u.send(u.get(this, "_guesses")?, "shown", &[Number(1.0)])?;
        if data.missing() {
            return Ok(Undefined);
        }
        let content = u.coerce(u.send(this, "kitContent", &[data])?, Kind::String);
        if !u.equals(content, u.get(this, "_kitDrawn")?) {
            u.set(this, "_kitDrawn", content)?;
            u.send(this, "drawKit", &[data])?;
        }
        if u.truth(from_server) {
            u.send(this, "askPresets", &[])?;
        }
        Ok(Undefined)
    }

    fn kit_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);

        let mut key: Value;

        let mut entry: Value;
        let mut item: Value;
        let fields = u.list(&[]);
        {
            let iteration_values = kit;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if !u.equals(key, u.text("items")) {
                    u.send(
                        fields,
                        "push",
                        &[u.add(&[key, u.text("="), u.at(kit, key)?])],
                    )?;
                }
            }
        }
        u.send(fields, "sort", &[])?;
        let worn = u.list(&[]);
        {
            let iteration_values = u.get(kit, "items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                item = u.send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[Number(f64::from(u.int(u.get(entry, "itemId")?) as u32))],
                )?;
                u.send(
                    worn,
                    "push",
                    &[u.add(&[
                        Number(f64::from(u.int(u.get(entry, "itemId")?) as u32)),
                        u.text("@"),
                        Number(f64::from(u.int(u.get(entry, "slotId")?) as u32)),
                        if item.missing() {
                            u.text("?")
                        } else {
                            if u.truth(u.get(item, "isStack")?) {
                                u.plus(
                                    u.text("x"),
                                    Number(f64::from(
                                        u.int(u.get(entry, "condition_or_stack")?) as u32
                                    )),
                                )
                            } else {
                                u.text("")
                            }
                        },
                        if (!u.get(entry, "enabled")?.missing())
                            && (!(u.truth(u.get(entry, "enabled")?)))
                        {
                            u.text("!")
                        } else {
                            u.text("")
                        },
                    ])],
                )?;
            }
        }
        u.send(worn, "sort", &[])?;
        Ok(u.coerce(
            u.add(&[
                u.send(fields, "join", &[u.text(",")])?,
                u.text(":"),
                u.get(
                    u.send(u.class("survarium.controls.PlayerInfo")?, "pockets", &[])?,
                    "key",
                )?,
                u.text(":"),
                u.send(worn, "join", &[u.text(",")])?,
            ]),
            Kind::String,
        ))
    }

    fn show_uses(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut id: Value;

        let mut entry: Value;

        let mut code: Value;
        let at = Number(f64::from(u.int(u.send(this, "perkKit", &[])?)));
        let kit = u.send(u.get(this, "_guesses")?, "shown", &[Number(1.0)])?;
        let mut kits = Flag(false);
        {
            let iteration_values = u.get(this, "_usesServer")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                kits = Flag(u.truth({
                    let test = kits;
                    if u.truth(test) {
                        test
                    } else {
                        Flag(
                            !u.equals(
                                Number(f64::from(
                                    (u.int(Number(f64::from(
                                        u.int(u.at(u.get(this, "_usesServer")?, id)?),
                                    ))))
                                    .wrapping_shr(u.int(
                                        u.get(
                                            u.class("survarium.player.LocalPlayerProfile")?,
                                            "USES_KITS",
                                        )?,
                                    )
                                        as u32),
                                )),
                                Number(0.0),
                            ),
                        )
                    }
                }));
            }
        }
        let known = Flag(u.truth({
            let test = {
                let test = {
                    let test = kits;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(at, Number(0.0), Comparison::GreaterEqual))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!kit.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    Number(f64::from(u.int(u.get(kit, "profileId")?) as u32)),
                    Number(f64::from(u.int(u.get(this, "_profileId")?) as u32)),
                ))
            }
        }));
        let held = u.record(&[]);
        let codes = u.record(&[]);
        {
            let iteration_values = u.get(this, "_usesServer")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                u.put(
                    codes,
                    id,
                    Number(f64::from(u.int(u.at(u.get(this, "_usesServer")?, id)?))),
                )?;
            }
        }
        if u.truth(known) {
            {
                let iteration_values = u.get(kit, "items")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    entry = u.at(iteration_values, key_of)?;
                    u.put(
                        held,
                        u.string(Number(f64::from(u.int(u.get(entry, "itemId")?) as u32))),
                        Flag(true),
                    )?;
                    if u.at(
                        codes,
                        u.string(Number(f64::from(u.int(u.get(entry, "itemId")?) as u32))),
                    )?
                    .missing()
                    {
                        u.put(
                            codes,
                            u.string(Number(f64::from(u.int(u.get(entry, "itemId")?) as u32))),
                            Number(0.0),
                        )?;
                    }
                }
            }
        }
        let kit_bit = Number(f64::from(u.int(Number(f64::from((1_i32).wrapping_shl(
            u.int(u.plus(
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "USES_KITS")?,
                at,
            )) as u32,
        ))))));
        let active = Number(f64::from(u.int(Number(f64::from(
            (1_i32).wrapping_shl(u.int(u.get(this, "_presetAt")?) as u32),
        )))));
        let uses = u.record(&[]);
        let changed = u.list(&[]);
        {
            let iteration_values = codes;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                code = Number(f64::from(u.int(u.at(codes, id)?)));
                if u.truth(known) {
                    code = Number(f64::from(u.int(if u.truth(u.at(held, id)?) {
                        Number(f64::from(u.int(code) | u.int(kit_bit)))
                    } else {
                        Number(f64::from(
                            u.int(code) & u.int(Number(f64::from(!u.int(kit_bit)))),
                        ))
                    })));
                    code = Number(f64::from(u.int(
                        if !u.equals(
                            Number(f64::from((u.int(code)).wrapping_shr(u.int(u.get(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "USES_KITS",
                            )?)
                                as u32))),
                            Number(0.0),
                        ) {
                            Number(f64::from(u.int(code) | u.int(active)))
                        } else {
                            Number(f64::from(
                                u.int(code) & u.int(Number(f64::from(!u.int(active)))),
                            ))
                        },
                    )));
                }
                if !u.equals(
                    Number(f64::from(
                        u.int(code)
                            & u.int(u.get(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "USES_PRESETS",
                            )?),
                    )),
                    Number(0.0),
                ) {
                    u.put(
                        uses,
                        id,
                        Number(f64::from(
                            u.int(code)
                                & u.int(u.get(
                                    u.class("survarium.player.LocalPlayerProfile")?,
                                    "USES_PRESETS",
                                )?),
                        )),
                    )?;
                }
                if !u.equals(
                    Number(f64::from(u.int(u.at(uses, id)?))),
                    Number(f64::from(u.int(u.at(u.get(this, "_presetUses")?, id)?))),
                ) {
                    u.send(changed, "push", &[Number(f64::from(u.int(id) as u32))])?;
                }
            }
        }
        {
            let iteration_values = u.get(this, "_presetUses")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                if u.at(codes, id)?.missing() {
                    u.send(changed, "push", &[Number(f64::from(u.int(id) as u32))])?;
                }
            }
        }
        u.set(this, "_presetUses", uses)?;
        Ok(changed)
    }

    fn draw_kit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        let mut item: Value;

        let mut j: Value;

        let mut id: Value;
        let mut marked: Value;
        u.send(this, "tellCharacter", &[data])?;
        let worn_before = u.record(&[]);
        let old_data = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        if u.truth(old_data) {
            j = Number(0.0);
            while u.compare(j, u.get(old_data, "length")?, Comparison::Less) {
                u.iteration()?;
                item = u.send(
                    u.get(this, "_playerInventory")?,
                    "getInventoryItem",
                    &[u.get(u.at(old_data, j)?, "itemId")?],
                )?;
                if (u.truth(item)) && (!(u.truth(u.get(item, "isStack")?))) {
                    u.put(worn_before, u.get(item, "itemId")?, Flag(true))?;
                    u.set(item, "equipped", Flag(false))?;
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
        }
        u.set(u.get(this, "_unresolvedItems")?, "length", Number(0.0))?;
        u.send(
            this,
            "tellQuickKeys",
            &[Number(f64::from(u.int(u.get(data, "profileId")?) as u32))],
        )?;
        u.set(this, "_slotItemsBefore", u.get(this, "_slotItems")?)?;
        u.set(this, "_slotItems", u.record(&[]))?;
        u.base_send(
            this,
            "survarium.controls.PlayerProfileBase",
            "fillProfileItems",
            &[data],
        )?;
        u.send(
            u.cast(
                u.get(this, "profileItems")?,
                u.class("scaleform.clik.core.UIComponent")?,
            ),
            "validateNow",
            &[],
        )?;
        u.set(this, "_slotItemsBefore", u.record(&[]))?;
        let changed = u.list(&[]);
        let new_data = u.cast(
            u.path(this, &["profileItems", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        let mut i = Number(0.0);
        while (!new_data.missing()) && (u.compare(i, u.get(new_data, "length")?, Comparison::Less))
        {
            u.iteration()?;
            item = u.send(
                u.get(this, "_playerInventory")?,
                "getInventoryItem",
                &[u.get(u.at(new_data, i)?, "itemId")?],
            )?;
            if (u.truth(item)) && (!(u.truth(u.get(item, "isStack")?))) {
                if u.truth(u.at(worn_before, u.get(item, "itemId")?)?) {
                    u.remove(worn_before, u.get(item, "itemId")?)?;
                } else {
                    u.send(changed, "push", &[u.get(item, "itemId")?])?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        {
            let iteration_values = worn_before;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                u.send(changed, "push", &[Number(f64::from(u.int(id) as u32))])?;
            }
        }
        {
            let iteration_values = u.send(this, "showUses", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                marked = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                if u.equals(u.send(changed, "indexOf", &[marked])?, Number(-1.0)) {
                    u.send(changed, "push", &[marked])?;
                }
            }
        }
        u.send(
            u.get(this, "_playerInventory")?,
            "redrawItems",
            &[changed, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn tell_character(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);

        let mut item: Value;
        let call = u.list(&[
            u.text("srp_shown_kit"),
            Number(f64::from(u.int(u.get(kit, "profileId")?) as u32)),
        ]);
        {
            let iteration_values = u.get(kit, "items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                u.send(
                    call,
                    "push",
                    &[
                        Number(f64::from(u.int(u.get(item, "slotId")?) as u32)),
                        if u.truth(u.send(
                            u.class("survarium.data.Guesses")?,
                            "guessedId",
                            &[Number(f64::from(u.int(u.get(item, "itemId")?) as u32))],
                        )?) {
                            Number(0.0)
                        } else {
                            Number(f64::from(u.int(u.get(item, "itemId")?) as u32))
                        },
                    ],
                )?;
            }
        }
        u.send(
            u.get(u.class("survarium.player.LocalPlayerProfile")?, "exe")?,
            "apply",
            &[Null, call],
        )?;
        Ok(Undefined)
    }

    fn create_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let profile_item = Value::arg(args, 0);
        let inventory_data = Value::arg(args, 1);

        if !(u.truth(u.get(inventory_data, "isStack")?)) {
            u.set(inventory_data, "equipped", Flag(true))?;
        }
        let slot = Number(f64::from(u.int(Number(f64::from(
            u.int(u.get(profile_item, "slotId")?) as u32
        ))) as u32));
        let enabled = Flag(u.truth(if !u.get(profile_item, "enabled")?.missing() {
            u.get(profile_item, "enabled")?
        } else {
            Flag(true)
        }));
        let value = Number(f64::from(
            u.int(if u.truth(u.get(inventory_data, "isStack")?) {
                u.get(profile_item, "condition_or_stack")?
            } else {
                u.get(inventory_data, "value")?
            }) as u32,
        ));
        let mut item_data = u.at(u.get(this, "_slotItemsBefore")?, slot)?;
        if ((((!item_data.missing())
            && (u.equals(
                u.get(item_data, "itemId")?,
                u.get(inventory_data, "itemId")?,
            )))
            && (u.equals(u.get(item_data, "stamp")?, u.get(inventory_data, "stamp")?)))
            && (u.equals(u.get(item_data, "value")?, value)))
            && (u.equals(u.get(item_data, "enabled")?, enabled))
        {
            u.set(item_data, "slotId", slot)?;
        } else {
            item_data = u.base_send(
                this,
                "survarium.controls.PlayerProfileBase",
                "createItem",
                &[profile_item, inventory_data],
            )?;
            u.set(item_data, "descriptor", u.get(item_data, "slotId")?)?;
        }
        u.put(u.get(this, "_slotItems")?, slot, item_data)?;
        Ok(item_data)
    }

    fn swap_quick_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value_1 = Number(f64::from(u.int(Value::arg(args, 0))));
        let value_2 = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(
            u.get(this, "_ammo_share")?,
            "swapElements",
            &[value_1, value_2],
        )?;
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["playerWeight", "textFieldLabel"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("equipment_weight")],
            )?,
        )?;
        if !u.get(this, "_weightIndicator")?.missing() {
            u.send(u.get(this, "_weightIndicator")?, "refresh", &[])?;
        }
        if !u.get(this, "_setBonus")?.missing() {
            u.send(
                u.get(this, "_setBonus")?,
                "showWorn",
                &[u.send(this, "wornDicts", &[])?],
            )?;
        }
        u.set(
            u.get(this, "btnShowAmmo")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("show_ammo")],
            )?,
        )?;
        u.send(this, "showPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn init(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.base_send(this, "survarium.controls.PlayerProfileBase", "init", &[e])?;
        u.set(u.get(this, "btnShowAmmo")?, "toggle", Flag(true))?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("equipment_weight")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[
                u.path(this, &["ammoContainer", "btn_cancel"])?,
                u.text("cancel"),
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[
                u.path(this, &["ammoContainer", "btn_apply"])?,
                u.text("refill_ammo_btn"),
            ],
        )?;
        u.set(
            u.get(this, "checkbox_autorepair")?,
            "visible",
            u.set(u.get(this, "checkbox_autobuy")?, "visible", Flag(false))?,
        )?;
        u.send(
            u.get(this, "ammoContainer")?,
            "addChildAt",
            &[
                u.cast(u.get(this, "_ammo_share")?, u.class("DisplayObject")?),
                u.send(
                    u.get(this, "ammoContainer")?,
                    "getChildIndex",
                    &[u.path(this, &["ammoContainer", "maskSprite"])?],
                )?,
            ],
        )?;
        u.set(u.get(this, "_ammo_share")?, "x", Number(10.0))?;
        u.set(u.get(this, "_ammo_share")?, "y", Number(10.0))?;
        u.set(
            u.get(this, "_ammo_share")?,
            "acceptButton",
            u.path(this, &["ammoContainer", "btn_apply"])?,
        )?;
        u.set(
            u.get(this, "_ammo_share")?,
            "cancelButton",
            u.path(this, &["ammoContainer", "btn_cancel"])?,
        )?;
        u.send(
            u.get(this, "btnShowAmmo")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onAmmoButton")?],
        )?;
        u.set(u.get(this, "ammoContainer")?, "shift", Number(-575.0))?;
        u.send(
            u.get(this, "ammoContainer")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CLOSE")?,
                u.get(this, "onAmmoButtonSwitch")?,
            ],
        )?;
        u.send(this, "makePresets", &[])?;
        Ok(Undefined)
    }

    fn on_ammo_button_switch(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.path(this, &["btnShowAmmo", "selected"])?, Flag(true)) {
            u.set(u.get(this, "btnShowAmmo")?, "selected", Flag(false))?;
            u.send(this, "onAmmoButton", &[])?;
        }
        Ok(Undefined)
    }

    fn on_ammo_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["btnShowAmmo", "selected"])?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(10.0)],
            )?;
            u.set(u.get(this, "_ammo_share")?, "shown", Flag(true))?;
            u.set(
                u.get(this, "btnShowAmmo")?,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("hide_ammo")],
                )?,
            )?;
            if u.truth(u.get(this, "_tween")?) {
                u.send(u.get(this, "_tween")?, "reset", &[])?;
                u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
            }
            u.set(
                u.get(this, "stage")?,
                "focus",
                u.get(this, "ammoContainer")?,
            )?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("ammo_container_showed")],
            )?;
            u.set(
                this,
                "_tween",
                u.construct(
                    u.class("scaleform.clik.motion.Tween")?,
                    &[
                        Number(250.0),
                        u.get(this, "ammoContainer")?,
                        u.record(&[("shift", Number(0.0))]),
                        u.record(&[(
                            "ease",
                            u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                        )]),
                    ],
                )?,
            )?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(9.0)],
            )?;
            u.set(
                u.get(this, "btnShowAmmo")?,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("show_ammo")],
                )?,
            )?;
            if u.truth(u.get(this, "_tween")?) {
                u.send(u.get(this, "_tween")?, "reset", &[])?;
                u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
            }
            u.set(u.get(this, "stage")?, "focus", this)?;
            if u.truth(u.path(this, &["ammoContainer", "btn_apply", "enabled"])?) {
                u.send(u.get(this, "_ammo_share")?, "setAmmo", &[])?;
            }
            u.set(u.get(this, "_ammo_share")?, "shown", Flag(false))?;
            u.set(
                this,
                "_tween",
                u.construct(
                    u.class("scaleform.clik.motion.Tween")?,
                    &[
                        Number(250.0),
                        u.get(this, "ammoContainer")?,
                        u.record(&[("shift", Number(-575.0))]),
                        u.record(&[(
                            "ease",
                            u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                        )]),
                    ],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn change_index_by_filter(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "index")?, Number(0.0)) {
            u.send(
                u.path(this, &["_playerPaperDoll", "ammoControl"])?,
                "reflow",
                &[Null, u.text("playerProfile"), Number(4.0)],
            )?;
        } else {
            u.send(
                u.path(this, &["_playerPaperDoll", "ammoControl"])?,
                "reflow",
                &[Null, u.text("playerProfile"), Number(-1.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn answer_take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        if (((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing()))
            || (!u.equals(
                Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?)),
                u.get(this, "ACTION_MARK")?,
            ))
        {
            return Ok(Flag(false));
        }
        let head = u.send(
            u.string(u.get(u.at(rows, Number(0.0))?, "nickname")?),
            "split",
            &[u.text(";")],
        )?;
        if (!u.get(this, "me")?.missing()) && (u.equals(u.at(head, Number(0.0))?, u.text("K1"))) {
            u.send(
                u.get(this, "me")?,
                "takeAnswer",
                &[Number(f64::from(u.int(u.at(head, Number(1.0))?)))],
            )?;
        }
        Ok(Flag(true))
    }

    fn take_answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let answer = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut dropped: Value;
        let mut made: Value;
        if u.equals(answer, Number(0.0)) {
            u.send(u.class("survarium.item.RerollPreview")?, "clear", &[])?;
            u.send(this, "askServer", &[Number(2097500001.0)])?;
            if !u.get(this, "resetRerollWindow")?.missing() {
                u.send(this, "resetRerollWindow", &[])?;
            }
        }
        let answered = u.send(u.get(this, "_guesses")?, "answer", &[answer])?;
        if u.truth(u.get(answered, "rollItem")?) {
            u.send(
                u.class("survarium.item.RerollPreview")?,
                "confirmed",
                &[u.get(answered, "rollItem")?],
            )?;
        }
        {
            let iteration_values = u.get(answered, "dropped")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dropped = u.at(iteration_values, key_of)?;
                if u.equals(u.get(dropped, "kind")?, Number(5.0)) {
                    u.send(
                        u.class("survarium.item.RerollPreview")?,
                        "confirmed",
                        &[u.get(dropped, "rollItem")?],
                    )?;
                } else if u.equals(u.get(dropped, "kind")?, Number(6.0)) {
                    u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "dropCall",
                        &[dropped],
                    )?;
                }
            }
        }
        u.send(
            this,
            "drawParts",
            &[u.get(answered, "adopted")?, Flag(true)],
        )?;
        u.send(
            this,
            "drawParts",
            &[
                Number(f64::from(
                    u.int(u.get(answered, "redraw")?)
                        & u.int(Number(f64::from(!u.int(u.get(answered, "adopted")?)))),
                )),
                Flag(false),
            ],
        )?;
        {
            let iteration_values = u.get(answered, "released")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                made = u.at(iteration_values, key_of)?;
                u.send(this, "sendHeld", &[made])?;
            }
        }
        Ok(Undefined)
    }

    fn presets_take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        if ((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing())
        {
            return Ok(Flag(false));
        }
        let place = Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?));
        if (u.compare(place, u.get(this, "PRESETS_FIRST")?, Comparison::Less))
            || (u.compare(place, u.get(this, "PRESETS_LAST")?, Comparison::Greater))
        {
            return Ok(Flag(false));
        }
        if !u.get(this, "me")?.missing() {
            match (|| -> Reply<Option<Value>> {
                u.send(u.get(this, "me")?, "takePresets", &[rows])?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Flag(true))
    }

    fn squad_soldier(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "commander")?)))
            }
        })))
    }

    fn may_play(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!(u.truth(u.send(this, "squadSoldier", &[])?)));
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.get(this, "me")?.missing());
                    if u.truth(test) {
                        test
                    } else {
                        {
                            let test = u.path(this, &["me", "_reasonsKnown"])?;
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(u.path(this, &["me", "_blocks"])?, Number(0.0)))
                            }
                        }
                    }
                }
            }
        })))
    }

    fn may_create(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!(u.truth(u.send(this, "squadSoldier", &[])?)));
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.get(this, "me")?.missing());
                    if u.truth(test) {
                        test
                    } else {
                        {
                            let test = u.path(this, &["me", "_reasonsKnown"])?;
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(
                                    Number(f64::from(
                                        u.int(u.path(this, &["me", "_blocks"])?)
                                            & u.int(u.get(this, "BLOCK_MAINTENANCE")?),
                                    )),
                                    Number(0.0),
                                ))
                            }
                        }
                    }
                }
            }
        })))
    }

    fn reasons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut reason: Value;
        let lines = u.list(&[]);
        if u.truth(u.send(this, "squadSoldier", &[])?) {
            u.send(
                lines,
                "push",
                &[u.send(
                    this,
                    "noStop",
                    &[u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_rooms_code_17")],
                    )?],
                )?],
            )?;
        }
        if u.get(this, "me")?.missing() {
            return Ok(u.coerce(u.send(lines, "join", &[u.text("\x0a")])?, Kind::String));
        }
        {
            let iteration_values = u.get(this, "REASONS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                reason = u.at(iteration_values, key_of)?;
                if u.equals(
                    Number(f64::from(
                        u.int(u.path(this, &["me", "_blocks"])?)
                            & u.int(Number(f64::from(u.int(u.get(reason, "bit")?)))),
                    )),
                    Number(0.0),
                ) {
                    continue;
                }
                u.send(
                    lines,
                    "push",
                    &[u.send(
                        this,
                        "noStop",
                        &[u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.string(u.get(reason, "key")?),
                                u.send(
                                    u.class("Math")?,
                                    "max",
                                    &[Number(0.0), u.path(this, &["me", "_maintenanceMinutes"])?],
                                )?,
                            ],
                        )?],
                    )?],
                )?;
            }
        }
        Ok(u.coerce(u.send(lines, "join", &[u.text("\x0a")])?, Kind::String))
    }

    fn no_stop(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut text = u.coerce(Value::arg(args, 0), Kind::String);

        while (u.compare(u.get(text, "length")?, Number(0.0), Comparison::Greater))
            && ((u.equals(
                u.send(
                    text,
                    "charAt",
                    &[Number((u.number(u.get(text, "length")?)) - (1.0))],
                )?,
                u.text("."),
            )) || (u.equals(
                u.send(
                    text,
                    "charAt",
                    &[Number((u.number(u.get(text, "length")?)) - (1.0))],
                )?,
                u.text(" "),
            )))
        {
            u.iteration()?;
            text = u.coerce(
                u.send(
                    text,
                    "substr",
                    &[
                        Number(0.0),
                        Number((u.number(u.get(text, "length")?)) - (1.0)),
                    ],
                )?,
                Kind::String,
            );
        }
        Ok(u.coerce(text, Kind::String))
    }

    fn reason_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let parent = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let h = Number(u.number(Value::arg(args, 4)));

        if !u.equals(u.send(this, "reasons", &[])?, u.text("")) {
            return u.send(
                u.class("survarium.player.ReasonsTip")?,
                "over",
                &[parent, x, y, w, h, u.send(this, "reasons", &[])?],
            );
        }
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.send(parent, "addChild", &[holder])?;
        Ok(holder)
    }

    fn may_enter(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let max_level = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut preset: Value;
        if u.truth(u.send(this, "squadSoldier", &[])?) {
            return Ok(Flag(false));
        }
        if u.truth(u.send(this, "mayPlay", &[])?) {
            return Ok(Flag(true));
        }
        if (!(u.truth(u.path(this, &["me", "_reasonsKnown"])?)))
            || (!u.equals(
                Number(f64::from(
                    u.int(u.path(this, &["me", "_blocks"])?)
                        & u.int(u.get(this, "BLOCK_MAINTENANCE")?),
                )),
                Number(0.0),
            ))
        {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);

        while u.compare(i, u.get(this, "PRESET_COUNT")?, Comparison::Less) {
            u.iteration()?;
            preset = u.at(u.path(this, &["me", "_presets"])?, i)?;
            if (((!u.equals(i, u.path(this, &["me", "_presetAt"])?))
                && (u.truth(u.get(preset, "known")?)))
                && (u.compare(
                    u.get(preset, "level")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                )))
                && ((u.compare(max_level, Number(0.0), Comparison::LessEqual))
                    || (u.compare(u.get(preset, "level")?, max_level, Comparison::LessEqual)))
            {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn in_loadout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "me")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    Number(f64::from(u.int(u.at(
                        u.path(this, &["me", "_presetUses"])?,
                        u.string(item_id),
                    )?))),
                    Number(0.0),
                ))
            }
        })))
    }

    fn sell_warning(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.get(this, "me")?.missing() {
            return Ok(u.text(""));
        }
        let mask = Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.path(this, &["me", "_presetUses"])?, u.string(item_id))?),
        )))));
        let items = u.list(&[]);
        let mut n = Number(f64::from(u.int(Number(1.0))));

        while u.compare(n, u.get(this, "PRESET_COUNT")?, Comparison::LessEqual) {
            u.iteration()?;
            if !u.equals(
                Number(f64::from(
                    u.int(mask)
                        & u.int(Number(f64::from(
                            (1_i32).wrapping_shl(u.int(Number((u.number(n)) - (1.0))) as u32),
                        ))),
                )),
                Number(0.0),
            ) {
                u.send(items, "push", &[u.send(this, "loadoutName", &[n])?])?;
            }
            n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
        }
        if u.equals(u.get(items, "length")?, Number(0.0)) {
            return Ok(u.text(""));
        }
        let last = u.coerce(u.string(u.send(items, "pop", &[])?), Kind::String);
        let used = u.coerce(
            if u.equals(u.get(items, "length")?, Number(0.0)) {
                last
            } else {
                u.add(&[
                    u.send(items, "join", &[u.text(", ")])?,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_loadout_sell_and")],
                    )?,
                    last,
                ])
            },
            Kind::String,
        );
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[u.text("st_srp_loadout_sell_used"), used],
            )?,
            Kind::String,
        ))
    }

    fn loadout_mark(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut last: Value;
        let mut k: Value;
        if u.get(this, "me")?.missing() {
            return Ok(u.text(""));
        }
        let mask = Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.path(this, &["me", "_presetUses"])?, u.string(item_id))?),
        )))));
        let parts = u.list(&[]);
        let mut n = Number(0.0);

        while u.compare(n, u.get(this, "PRESET_COUNT")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                Number(f64::from(
                    u.int(mask) & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(n) as u32)))),
                )),
                Number(0.0),
            ) {
                n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
                continue;
            }
            last = Number(f64::from(u.int(n)));

            while (u.compare(
                u.plus(last, Number(1.0)),
                u.get(this, "PRESET_COUNT")?,
                Comparison::Less,
            )) && (!u.equals(
                Number(f64::from(
                    u.int(mask)
                        & u.int(Number(f64::from(
                            (1_i32).wrapping_shl(u.int(u.plus(last, Number(1.0))) as u32),
                        ))),
                )),
                Number(0.0),
            )) {
                u.iteration()?;
                last = Number(f64::from(u.int(Number((u.number(last)) + 1.0))));
            }
            if u.compare(
                Number((u.number(last)) - (u.number(n))),
                Number(2.0),
                Comparison::GreaterEqual,
            ) {
                u.send(
                    parts,
                    "push",
                    &[u.add(&[
                        u.at(u.get(this, "ROMAN")?, n)?,
                        u.text("-"),
                        u.at(u.get(this, "ROMAN")?, last)?,
                    ])],
                )?;
            } else {
                k = Number(f64::from(u.int(n)));

                while u.compare(k, last, Comparison::LessEqual) {
                    u.iteration()?;
                    u.send(parts, "push", &[u.at(u.get(this, "ROMAN")?, k)?])?;
                    k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                }
            }
            n = Number(f64::from(u.int(u.plus(last, Number(1.0)))));
        }
        Ok(u.coerce(u.send(parts, "join", &[u.text(" ")])?, Kind::String))
    }

    fn make_presets(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_COUNT",
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                u.get(this, "_presets")?,
                "push",
                &[u.record(&[
                    ("known", Flag(false)),
                    ("saved", Flag(false)),
                    ("level", Number(-1.0)),
                    ("build", Number(0.0)),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            this,
            "_titleCentre",
            u.plus(
                u.path(this, &["labelText", "x"])?,
                Number((u.number(u.path(this, &["labelText", "width"])?)) / (2.0)),
            ),
        )?;
        let format = if u.compare(
            u.path(this, &["labelText", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.send(u.get(this, "labelText")?, "getTextFormat", &[])?
        } else {
            u.path(this, &["labelText", "defaultTextFormat"])?
        };
        u.set(this, "_presetFont", u.get(format, "font")?)?;
        u.set(this, "_presetBold", u.get(format, "bold")?)?;
        u.set(
            format,
            "size",
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "TITLE_SIZE",
            )?,
        )?;
        u.set(u.get(this, "labelText")?, "defaultTextFormat", format)?;
        u.send(u.get(this, "labelText")?, "setTextFormat", &[format])?;
        u.set(
            u.get(this, "labelText")?,
            "width",
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "TITLE_TEXT_W",
            )?,
        )?;
        u.set(
            u.get(this, "labelText")?,
            "height",
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "TITLE_TEXT_H",
            )?,
        )?;
        u.set(
            u.get(this, "labelText")?,
            "y",
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "TITLE_TEXT_Y",
            )?,
        )?;
        u.set(
            this,
            "_titleX",
            Number(
                (u.number(u.get(this, "_titleCentre")?))
                    - ((u.number(u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "TITLE_TEXT_W",
                    )?)) / (2.0)),
            ),
        )?;
        u.set(u.get(this, "labelText")?, "mouseEnabled", Flag(false))?;
        u.set(this, "_presetTitle", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "_presetTitle")?,
            "x",
            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_X")?,
        )?;
        u.set(
            u.get(this, "_presetTitle")?,
            "y",
            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_Y")?,
        )?;
        u.send(
            u.path(this, &["_presetTitle", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_presetTitle", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
            ],
        )?;
        u.send(u.path(this, &["_presetTitle", "graphics"])?, "endFill", &[])?;
        u.set(u.get(this, "_presetTitle")?, "mouseChildren", Flag(false))?;
        u.set(this, "_presetGlow", u.construct(u.class("Shape")?, &[])?)?;
        u.send(
            u.get(this, "_presetTitle")?,
            "addChild",
            &[u.get(this, "_presetGlow")?],
        )?;
        u.set(this, "_presetCaret", u.construct(u.class("Shape")?, &[])?)?;
        u.send(
            u.get(this, "_presetTitle")?,
            "addChild",
            &[u.get(this, "_presetCaret")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "_presetTitle")?])?;
        u.send(
            this,
            "setChildIndex",
            &[
                u.get(this, "labelText")?,
                Number((u.number(u.get(this, "numChildren")?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "_presetTitle")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onPresetOver")?,
            ],
        )?;
        u.send(
            u.get(this, "_presetTitle")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onPresetOut")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onPanelPress")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onPresetsGone")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[u.text("hide"), u.get(this, "onPresetsGone")?],
        )?;
        u.set(
            u.class("survarium.char.SkillBuilds")?,
            "ask",
            u.get(this, "askSkillBuild")?,
        )?;
        u.set(
            u.class("survarium.char.SkillBuilds")?,
            "askIcon",
            u.get(this, "askSkillIcon")?,
        )?;
        u.send(this, "showPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn lobby_live(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "me")?.missing() {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "me")?,
            "_reasonsFallback",
            u.construct(
                u.class("Timer")?,
                &[u.get(this, "REASONS_FALLBACK_MS")?, Number(1.0)],
            )?,
        )?;
        u.send(
            u.path(this, &["me", "_reasonsFallback"])?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                u.path(this, &["me", "onReasonsFallback"])?,
            ],
        )?;
        u.send(u.path(this, &["me", "_reasonsFallback"])?, "start", &[])?;
        u.set(
            u.get(this, "me")?,
            "_presetsRetry",
            u.construct(u.class("Timer")?, &[Number(2000.0), Number(0.0)])?,
        )?;
        u.send(
            u.path(this, &["me", "_presetsRetry"])?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.path(this, &["me", "onPresetsRetry"])?,
            ],
        )?;
        u.send(u.path(this, &["me", "_presetsRetry"])?, "start", &[])?;
        u.send(u.get(this, "me")?, "askPresets", &[])?;
        u.send(u.get(this, "me")?, "askServer", &[Number(2094000000.0)])?;
        Ok(Undefined)
    }

    fn reasons_known(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "me")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["me", "_reasonsKnown"])?
            }
        })))
    }

    fn on_reasons_fallback(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_reasonsKnown")?) {
            return Ok(Undefined);
        }
        u.set(this, "_reasonsKnown", Flag(true))?;
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
                "kitsChanged",
                &[],
            )?;
        }
        Ok(Undefined)
    }

    fn on_presets_retry(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_presetsSeen")?) {
            u.send(u.get(this, "_presetsRetry")?, "stop", &[])?;
            return Ok(Undefined);
        }
        u.set(this, "_presetsAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "askServer",
            &[u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESETS_FIRST",
            )?],
        )?;
        Ok(Undefined)
    }

    fn preset_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        let detail = u.coerce(u.send(this, "presetGear", &[i])?, Kind::String);
        Ok(u.coerce(
            u.plus(
                u.send(this, "presetName", &[i])?,
                if !u.equals(detail, u.text("")) {
                    u.plus(u.text(" · "), detail)
                } else {
                    u.text("")
                },
            ),
            Kind::String,
        ))
    }

    fn preset_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "loadoutName",
                &[u.plus(i, Number(1.0))],
            )?,
            Kind::String,
        ))
    }

    fn loadout_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let number = Number(f64::from(u.int(Value::arg(args, 0))));

        let own = u.coerce(
            u.send(
                u.class("survarium.item.ItemNames")?,
                "loadoutName",
                &[number],
            )?,
            Kind::String,
        );
        Ok(u.coerce(
            if !own.missing() {
                own
            } else {
                u.send(this, "stockLoadoutName", &[number])?
            },
            Kind::String,
        ))
    }

    fn stock_loadout_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let number = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_loadout_title")],
                )?,
                u.text(" "),
                number,
            ]),
            Kind::String,
        ))
    }

    fn on_loadout_names(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "showPresetTitle", &[])?;
        if !u.get(this, "_presetList")?.missing() {
            u.send(this, "fillPresetRows", &[])?;
        }
        Ok(Undefined)
    }

    fn rename_preset_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            u.class("survarium.item.ItemNames")?,
            "renameLoadout",
            &[u.get(outer, "number")?, text],
        )?;
        Ok(Undefined)
    }

    fn rename_preset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("number", Number(0.0))]);
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        u.send(this, "closePresetList", &[])?;
        u.set(scope, "number", u.plus(i, Number(1.0)))?;
        let custom = u.coerce(
            u.send(
                u.class("survarium.item.ItemNames")?,
                "loadoutName",
                &[u.get(scope, "number")?],
            )?,
            Kind::String,
        );
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("rename"),
                u.record(&[
                    (
                        "windowLabel",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("change")],
                        )?,
                    ),
                    (
                        "acceptLabel",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("ok")],
                        )?,
                    ),
                    (
                        "cancelLabel",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("cancel")],
                        )?,
                    ),
                    (
                        "defaultText",
                        u.send(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "stockLoadoutName",
                            &[u.get(scope, "number")?],
                        )?,
                    ),
                    (
                        "currentName",
                        if custom.missing() { u.text("") } else { custom },
                    ),
                    ("allowEmpty", Flag(!custom.missing())),
                    ("accept", u.bind(scope, rename_preset_callback)),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn row_rename_icon(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        let button = u.construct(u.class("BtnRenameProfile")?, &[])?;
        let icon = u.construct(u.class("Sprite")?, &[])?;
        u.send(icon, "addChild", &[button])?;
        u.set(icon, "mouseEnabled", Flag(false))?;
        u.set(icon, "mouseChildren", Flag(false))?;
        let mut bounds = u.send(button, "getBounds", &[icon])?;
        if u.compare(
            u.get(bounds, "height")?,
            u.get(u.class("survarium.player.LocalPlayerProfile")?, "RENAME_H")?,
            Comparison::Greater,
        ) {
            u.set(
                button,
                "scaleX",
                u.set(
                    button,
                    "scaleY",
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "RENAME_H")?,
                        )) / (u.number(u.get(bounds, "height")?)),
                    ),
                )?,
            )?;
            bounds = u.send(button, "getBounds", &[icon])?;
        }
        {
            let target_obj = button;
            u.set(
                target_obj,
                "x",
                Number((u.number(u.get(target_obj, "x")?)) - (u.number(u.get(bounds, "left")?))),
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
            icon,
            "y",
            Number(
                (u.number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?))
                    / (2.0),
            ),
        )?;
        u.set(icon, "alpha", Number(0.5))?;
        Ok(icon)
    }

    fn preset_rename_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = if (u.compare(i, Number(0.0), Comparison::GreaterEqual))
            && (u.compare(
                i,
                u.path(this, &["_presetRows", "length"])?,
                Comparison::Less,
            )) {
            u.cast(u.at(u.get(this, "_presetRows")?, i)?, u.class("Sprite")?)
        } else {
            Null
        };
        Ok(if row.missing() {
            Null
        } else {
            u.cast(
                u.send(row, "getChildAt", &[Number(3.0)])?,
                u.class("Sprite")?,
            )
        })
    }

    fn on_preset_rename(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));
        let stage_x = Number(u.number(Value::arg(args, 1)));
        let stage_y = Number(u.number(Value::arg(args, 2)));

        let icon = u.send(this, "presetRenameIcon", &[i])?;
        Ok(Flag(u.truth({
            let test = Flag(!icon.missing());
            if !u.truth(test) {
                test
            } else {
                u.send(icon, "hitTestPoint", &[stage_x, stage_y, Flag(false)])?
            }
        })))
    }

    fn preset_detail(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        let detail = u.coerce(u.send(this, "presetGear", &[i])?, Kind::String);
        if u.equals(detail, u.text("")) {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            u.add(&[
                detail,
                u.text(" · "),
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_skill_build")],
                )?,
                u.text(" "),
                u.plus(u.send(this, "presetBuild", &[i])?, Number(1.0)),
            ]),
            Kind::String,
        ))
    }

    fn preset_build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if (u.equals(i, u.get(this, "_presetAt")?))
                && (u.truth(u.get(u.class("survarium.char.SkillBuilds")?, "known")?))
            {
                u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?
            } else {
                Number(f64::from(
                    u.int(u.get(u.at(u.get(this, "_presets")?, i)?, "build")?),
                ))
            },
        ))))
    }

    fn preset_gear(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        let preset = u.at(u.get(this, "_presets")?, i)?;
        if !(u.truth(u.get(preset, "known")?)) {
            return Ok(u.text(""));
        }
        if !(u.truth(u.get(preset, "saved")?)) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_loadout_empty")],
                )?,
                Kind::String,
            ));
        }
        if u.compare(u.get(preset, "level")?, Number(0.0), Comparison::Less) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_loadout_unfit")],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("clan_players_level_label")],
                )?,
                u.text(" "),
                u.send(
                    u.class("survarium.Util")?,
                    "equipmentLevel",
                    &[u.get(preset, "level")?],
                )?,
            ]),
            Kind::String,
        ))
    }

    fn preset_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if u.compare(
                u.get(this, "_presetPending")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                u.get(this, "_presetPending")?
            } else {
                u.get(this, "_presetAt")?
            },
        ))))
    }

    fn show_preset_title(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_presetTitle")?.missing() {
            u.set(
                u.get(this, "labelText")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("paperdoll_label")],
                )?,
            )?;
            return Ok(Undefined);
        }
        let ready = Flag(u.truth(u.get(this, "_presetsSeen")?));
        u.set(
            u.get(this, "labelText")?,
            "text",
            if u.truth(ready) {
                u.send(this, "presetLabel", &[u.send(this, "presetShown", &[])?])?
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("paperdoll_label")],
                )?
            },
        )?;
        let shift = Number(u.number(if u.truth(ready) {
            Number(
                (u.number(u.plus(
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_GAP")?,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_W")?,
                ))) / (2.0),
            )
        } else {
            Number(0.0)
        }));
        u.set(
            u.get(this, "labelText")?,
            "x",
            Number((u.number(u.get(this, "_titleX")?)) - (u.number(shift))),
        )?;
        u.set(u.get(this, "_presetCaret")?, "visible", ready)?;
        u.set(
            u.get(this, "_presetCaret")?,
            "x",
            Number(
                (u.number(u.add(&[
                    Number((u.number(u.get(this, "_titleCentre")?)) - (u.number(shift))),
                    Number((u.number(u.path(this, &["labelText", "textWidth"])?)) / (2.0)),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_GAP")?,
                ]))) - (u
                    .number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_X")?)),
            ),
        )?;
        u.set(
            u.get(this, "_presetCaret")?,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    Number(
                        ((u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
                        )) / (2.0))
                            - ((u.number(u.get(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "CARET_H",
                            )?)) / (2.0)),
                    ),
                    Number(2.0),
                )],
            )?,
        )?;
        u.set(u.get(this, "_presetTitle")?, "buttonMode", {
            let test = ready;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_presetsLocked")?)))
            }
        })?;
        u.send(this, "drawPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn draw_preset_title(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_presetTitle")?.missing() {
            return Ok(Undefined);
        }
        let open = Flag(!u.get(this, "_presetList")?.missing());
        let live = Flag(u.truth({
            let test = u.get(this, "_presetsSeen")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_presetsLocked")?)))
            }
        }));
        let g = u.path(this, &["_presetGlow", "graphics"])?;
        u.send(g, "clear", &[])?;
        if (u.truth(live)) && ((u.truth(open)) || (u.truth(u.get(this, "_presetHover")?))) {
            u.send(
                g,
                "beginFill",
                &[
                    Number(16777215.0),
                    u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "HOVER_ALPHA",
                    )?,
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        if (u.truth(live)) && (u.truth(open)) {
            u.send(g, "beginFill", &[Number(16777215.0), Number(0.1)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
                        )) - (1.0),
                    ),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(1.0),
                    Number(1.0),
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
                        )) - (2.0),
                    ),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                        )) - (1.0),
                    ),
                    Number(1.0),
                    Number(1.0),
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
                        )) - (2.0),
                    ),
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        let c = u.path(this, &["_presetCaret", "graphics"])?;
        u.send(c, "clear", &[])?;
        u.send(
            c,
            "beginFill",
            &[
                u.path(this, &["labelText", "textColor"])?,
                if u.truth(live) {
                    Number(1.0)
                } else {
                    Number(0.35)
                },
            ],
        )?;
        if u.truth(open) {
            u.send(
                c,
                "moveTo",
                &[
                    Number(0.0),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_H")?,
                ],
            )?;
            u.send(
                c,
                "lineTo",
                &[
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_W")?,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_H")?,
                ],
            )?;
            u.send(
                c,
                "lineTo",
                &[
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_W")?,
                        )) / (2.0),
                    ),
                    Number(0.0),
                ],
            )?;
            u.send(
                c,
                "lineTo",
                &[
                    Number(0.0),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_H")?,
                ],
            )?;
        } else {
            u.send(c, "moveTo", &[Number(0.0), Number(0.0)])?;
            u.send(
                c,
                "lineTo",
                &[
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_W")?,
                    Number(0.0),
                ],
            )?;
            u.send(
                c,
                "lineTo",
                &[
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_W")?,
                        )) / (2.0),
                    ),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "CARET_H")?,
                ],
            )?;
            u.send(c, "lineTo", &[Number(0.0), Number(0.0)])?;
        }
        u.send(c, "endFill", &[])?;
        Ok(Undefined)
    }

    fn on_preset_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_presetHover", Flag(true))?;
        u.send(this, "drawPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn on_preset_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_presetHover", Flag(false))?;
        u.send(this, "drawPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn on_panel_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (u.get(this, "_presetTitle")?.missing())
            || ((!u.equals(u.get(e, "target")?, this))
                && (!u.equals(u.get(e, "target")?, u.get(this, "_presetTitle")?)))
        {
            return Ok(Undefined);
        }
        if u.truth(u.send(
            u.get(this, "_presetTitle")?,
            "hitTestPoint",
            &[u.get(e, "stageX")?, u.get(e, "stageY")?, Flag(false)],
        )?) {
            if !u.get(this, "_presetList")?.missing() {
                u.send(this, "closePresetList", &[])?;
            } else {
                u.send(this, "openPresetList", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn choose_preset_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage_x = Number(u.number(Value::arg(args, 0)));
        let stage_y = Number(u.number(Value::arg(args, 1)));

        let mut row: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_presetRows", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            row = u.cast(
                u.at(u.get(this, "_presetRows")?, i)?,
                u.class("DisplayObject")?,
            );
            if u.truth(u.send(row, "hitTestPoint", &[stage_x, stage_y, Flag(false)])?) {
                if u.truth(u.send(this, "onPresetRename", &[i, stage_x, stage_y])?) {
                    u.send(this, "renamePreset", &[i])?;
                } else {
                    u.send(this, "choosePreset", &[i])?;
                }
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn open_preset_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut cell: Value;
        if (((!u.get(this, "_presetList")?.missing())
            || (!(u.truth(u.get(this, "_presetsSeen")?))))
            || (u.truth(u.get(this, "_presetsLocked")?)))
            || (u.get(this, "stage")?.missing())
        {
            return Ok(Undefined);
        }
        let list = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            list,
            "x",
            u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_X")?,
        )?;
        u.set(
            list,
            "y",
            u.plus(
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_Y")?,
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_H")?,
            ),
        )?;
        let g = u.get(list, "graphics")?;
        u.send(g, "beginFill", &[Number(2039840.0), Number(0.6)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                u.plus(
                    Number(
                        (u.number(u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "PRESET_COUNT",
                        )?)) * (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                        )),
                    ),
                    Number(2.0),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "beginFill", &[Number(197636.0), Number(0.97)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number(
                    (u.number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?))
                        - (2.0),
                ),
                Number(
                    (u.number(u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "PRESET_COUNT",
                    )?)) * (u
                        .number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?)),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.set(this, "_presetRows", u.list(&[]))?;
        u.set(this, "_presetRowOver", Number(-1.0))?;
        u.set(this, "_presetRowDown", Number(-1.0))?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_COUNT",
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            row = u.construct(u.class("Sprite")?, &[])?;
            u.set(row, "x", Number(1.0))?;
            u.set(
                row,
                "y",
                u.plus(
                    Number(1.0),
                    Number(
                        (u.number(i))
                            * (u.number(
                                u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                            )),
                    ),
                ),
            )?;
            u.set(row, "name", u.string(i))?;
            u.set(row, "buttonMode", Flag(true))?;
            u.set(row, "mouseChildren", Flag(false))?;
            u.send(row, "addChild", &[u.send(this, "rowText", &[])?])?;
            u.send(row, "addChild", &[u.send(this, "rowText", &[])?])?;
            cell = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                cell,
                "x",
                Number(
                    (((u.number(
                        u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                    )) - (2.0))
                        - (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_PAD")?,
                        )))
                        - ((u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_ICON")?,
                        )) / (2.0)),
                ),
            )?;
            u.set(
                cell,
                "y",
                Number(
                    (u.number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?))
                        / (2.0),
                ),
            )?;
            u.send(row, "addChild", &[cell])?;
            u.send(row, "addChild", &[u.send(this, "rowRenameIcon", &[])?])?;
            u.send(
                row,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onPresetRowOver")?,
                ],
            )?;
            u.send(
                row,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onPresetRowOut")?,
                ],
            )?;
            u.send(
                row,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onPresetRowDown")?,
                ],
            )?;
            u.send(
                row,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "onPresetRowUp")?,
                ],
            )?;
            u.send(
                row,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onPresetRow")?,
                ],
            )?;
            u.send(list, "addChild", &[row])?;
            u.send(u.get(this, "_presetRows")?, "push", &[row])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            list,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onPresetListPress")?,
            ],
        )?;
        u.set(this, "_presetList", list)?;
        u.send(this, "fillPresetRows", &[])?;
        u.send(this, "addChild", &[list])?;
        u.send(this, "drawPresetTitle", &[])?;
        u.send(
            u.class("survarium.controls.Transient")?,
            "open",
            &[
                list,
                u.get(this, "_presetTitle")?,
                u.get(this, "closePresetList")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn row_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(
            field,
            "defaultTextFormat",
            u.construct(
                u.class("TextFormat")?,
                &[
                    u.get(this, "_presetFont")?,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_SIZE")?,
                    Number(16777215.0),
                    u.get(this, "_presetBold")?,
                ],
            )?,
        )?;
        u.set(field, "embedFonts", Flag(true))?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(
                        u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                    )) - ((u.number(
                        u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_SIZE")?,
                    )) * (1.22)))
                        - (4.0))
                        / (2.0),
                )],
            )?,
        )?;
        u.set(
            field,
            "height",
            u.plus(
                Number(
                    (u.number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_SIZE")?))
                        * (1.22),
                ),
                Number(6.0),
            ),
        )?;
        Ok(field)
    }

    fn fill_preset_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut active: Value;
        let mut name_field: Value;
        let mut detail_field: Value;
        let mut cell: Value;
        let mut icon: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_presetRows", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            row = u.cast(u.at(u.get(this, "_presetRows")?, i)?, u.class("Sprite")?);
            active = Flag(u.equals(i, u.send(this, "presetShown", &[])?));
            name_field = u.cast(
                u.send(row, "getChildAt", &[Number(0.0)])?,
                u.class("TextField")?,
            );
            detail_field = u.cast(
                u.send(row, "getChildAt", &[Number(1.0)])?,
                u.class("TextField")?,
            );
            u.set(name_field, "text", u.send(this, "presetName", &[i])?)?;
            u.set(
                name_field,
                "textColor",
                if u.truth(active) {
                    Number(16777215.0)
                } else {
                    Number(15265522.0)
                },
            )?;
            u.set(
                name_field,
                "x",
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_PAD")?,
            )?;
            u.set(
                name_field,
                "width",
                u.plus(u.get(name_field, "textWidth")?, Number(8.0)),
            )?;
            u.set(
                u.send(this, "presetRenameIcon", &[i])?,
                "x",
                u.add(&[
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_PAD")?,
                    u.get(name_field, "textWidth")?,
                    Number(4.0),
                    u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "RENAME_GAP",
                    )?,
                ]),
            )?;
            u.set(detail_field, "text", u.send(this, "presetDetail", &[i])?)?;
            u.set(
                detail_field,
                "textColor",
                if u.truth(active) {
                    Number(15265522.0)
                } else {
                    Number(9675695.0)
                },
            )?;
            u.set(
                detail_field,
                "width",
                u.plus(u.get(detail_field, "textWidth")?, Number(8.0)),
            )?;
            u.set(
                detail_field,
                "x",
                Number(
                    ((((((u.number(
                        u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?,
                    )) - (2.0))
                        - (u.number(u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "ROW_PAD",
                        )?)))
                        - (u.number(u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "ROW_ICON",
                        )?)))
                        - (u.number(u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "ROW_ICON_GAP",
                        )?)))
                        - (u.number(u.get(detail_field, "textWidth")?)))
                        - (4.0),
                ),
            )?;
            cell = u.cast(
                u.send(row, "getChildAt", &[Number(2.0)])?,
                u.class("Sprite")?,
            );

            while u.compare(
                u.get(cell, "numChildren")?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                u.send(cell, "removeChildAt", &[Number(0.0)])?;
            }
            icon = if u.truth(u.get(u.at(u.get(this, "_presets")?, i)?, "known")?) {
                u.send(
                    u.class("survarium.char.SkillBuilds")?,
                    "buildIcon",
                    &[
                        u.send(this, "presetBuild", &[i])?,
                        u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_ICON")?,
                    ],
                )?
            } else {
                Null
            };
            if !icon.missing() {
                u.set(
                    icon,
                    "alpha",
                    if u.truth(active) {
                        Number(1.0)
                    } else {
                        Number(0.7)
                    },
                )?;
                u.send(cell, "addChild", &[icon])?;
            }
            u.send(this, "drawPresetRow", &[i])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn draw_preset_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.cast(u.at(u.get(this, "_presetRows")?, i)?, u.class("Sprite")?);
        let w = Number(
            (u.number(u.get(u.class("survarium.player.LocalPlayerProfile")?, "TITLE_W")?)) - (2.0),
        );
        let g = u.get(row, "graphics")?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.01)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                w,
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        if u.equals(i, u.send(this, "presetShown", &[])?) {
            u.send(g, "beginFill", &[Number(3943440.0), Number(0.6)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    w,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(g, "beginFill", &[Number(14722638.0), Number(1.0)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    Number(3.0),
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        u.set(
            u.send(this, "presetRenameIcon", &[i])?,
            "alpha",
            if u.equals(i, u.get(this, "_presetRowOver")?) {
                Number(1.0)
            } else {
                Number(0.5)
            },
        )?;
        if (u.equals(i, u.get(this, "_presetRowDown")?))
            || (u.equals(i, u.get(this, "_presetRowOver")?))
        {
            u.send(
                g,
                "beginFill",
                &[
                    Number(16777215.0),
                    if u.equals(i, u.get(this, "_presetRowDown")?) {
                        u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "PRESS_ALPHA",
                        )?
                    } else {
                        u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "HOVER_ALPHA",
                        )?
                    },
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    w,
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        if u.compare(
            i,
            Number(
                (u.number(u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "PRESET_COUNT",
                )?)) - (1.0),
            ),
            Comparison::Less,
        ) {
            u.send(g, "beginFill", &[Number(1976368.0), Number(1.0)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(
                        (u.number(
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "ROW_H")?,
                        )) - (1.0),
                    ),
                    w,
                    Number(1.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        Ok(Undefined)
    }

    fn preset_row_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let row = u.cast(u.get(e, "currentTarget")?, u.class("Sprite")?);
        Ok(Number(f64::from(u.int(if !row.missing() {
            Number(f64::from(u.int(u.get(row, "name")?)))
        } else {
            Number(-1.0)
        }))))
    }

    fn on_preset_row_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "_presetRowOver", u.send(this, "presetRowOf", &[e])?)?;
        u.send(this, "redrawPresetRows", &[])?;
        Ok(Undefined)
    }

    fn on_preset_row_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let at = Number(f64::from(u.int(u.send(this, "presetRowOf", &[e])?)));
        if u.equals(u.get(this, "_presetRowOver")?, at) {
            u.set(this, "_presetRowOver", Number(-1.0))?;
        }
        if u.equals(u.get(this, "_presetRowDown")?, at) {
            u.set(this, "_presetRowDown", Number(-1.0))?;
        }
        u.send(this, "redrawPresetRows", &[])?;
        Ok(Undefined)
    }

    fn on_preset_row_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "_presetRowDown", u.send(this, "presetRowOf", &[e])?)?;
        u.send(this, "redrawPresetRows", &[])?;
        Ok(Undefined)
    }

    fn on_preset_row_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_presetRowDown", Number(-1.0))?;
        u.send(this, "redrawPresetRows", &[])?;
        Ok(Undefined)
    }

    fn redraw_preset_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_presetRows", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(this, "drawPresetRow", &[i])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn on_preset_list_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "target")?, u.get(this, "_presetList")?) {
            u.send(
                this,
                "choosePresetAt",
                &[u.get(e, "stageX")?, u.get(e, "stageY")?],
            )?;
        }
        Ok(Undefined)
    }

    fn close_preset_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        if u.get(this, "_presetList")?.missing() {
            return Ok(Undefined);
        }
        let list = u.get(this, "_presetList")?;
        u.set(this, "_presetList", Null)?;
        u.send(u.class("survarium.controls.Transient")?, "closed", &[list])?;
        {
            let iteration_values = u.get(this, "_presetRows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(
                    row,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                        u.get(this, "onPresetRowOver")?,
                    ],
                )?;
                u.send(
                    row,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                        u.get(this, "onPresetRowOut")?,
                    ],
                )?;
                u.send(
                    row,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "onPresetRowDown")?,
                    ],
                )?;
                u.send(
                    row,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                        u.get(this, "onPresetRowUp")?,
                    ],
                )?;
                u.send(
                    row,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "CLICK")?,
                        u.get(this, "onPresetRow")?,
                    ],
                )?;
            }
        }
        u.set(this, "_presetRows", u.list(&[]))?;
        u.set(this, "_presetRowOver", Number(-1.0))?;
        u.set(this, "_presetRowDown", Number(-1.0))?;
        u.send(
            list,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onPresetListPress")?,
            ],
        )?;
        if !u.get(list, "parent")?.missing() {
            u.send(u.get(list, "parent")?, "removeChild", &[list])?;
        }
        u.send(this, "drawPresetTitle", &[])?;
        Ok(Undefined)
    }

    fn on_presets_gone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_presetHover", Flag(false))?;
        u.send(this, "closePresetList", &[])?;
        Ok(Undefined)
    }

    fn on_preset_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.send(e, "stopPropagation", &[])?;
        let at = Number(f64::from(u.int(u.send(this, "presetRowOf", &[e])?)));
        if u.truth(u.send(
            this,
            "onPresetRename",
            &[at, u.get(e, "stageX")?, u.get(e, "stageY")?],
        )?) {
            u.send(this, "renamePreset", &[at])?;
            return Ok(Undefined);
        }
        u.send(this, "choosePreset", &[at])?;
        Ok(Undefined)
    }

    fn choose_preset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let at = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(this, "closePresetList", &[])?;
        if (((u.truth(u.get(this, "_presetsLocked")?))
            || (u.compare(at, Number(0.0), Comparison::Less)))
            || (u.compare(
                at,
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "PRESET_COUNT",
                )?,
                Comparison::GreaterEqual,
            )))
            || (u.equals(at, u.send(this, "presetShown", &[])?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_presetPending", at)?;
        u.set(this, "_presetPendingAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(this, "showPresetTitle", &[])?;
        u.send(
            this,
            "askServer",
            &[u.add(&[
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "PRESET_CHOOSE",
                )?,
                at,
                Number(1.0),
            ])],
        )?;
        Ok(Undefined)
    }

    fn lock_presets(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let locked = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_presetsLocked", locked)?;
        if !u
            .get(u.class("survarium.upgrade.UpgradeWindow")?, "instance")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "instance")?,
                "keepNeededParts",
                &[],
            )?;
        }
        if u.truth(locked) {
            u.send(this, "closePresetList", &[])?;
        }
        if !u.get(this, "_presetTitle")?.missing() {
            u.send(this, "showPresetTitle", &[])?;
        }
        Ok(Undefined)
    }

    fn ask_presets(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let since = Number(f64::from(u.int(Number(
            (u.number(u.builtin(Builtin::Time, &[])?))
                - (u.number(u.get(this, "_presetsAskedAt")?)),
        ))));
        if u.compare(since, Number(2000.0), Comparison::Less) {
            if u.get(this, "_presetsLater")?.missing() {
                u.set(
                    this,
                    "_presetsLater",
                    u.construct(
                        u.class("Timer")?,
                        &[Number((2000.0) - (u.number(since))), Number(1.0)],
                    )?,
                )?;
                u.send(
                    u.get(this, "_presetsLater")?,
                    "addEventListener",
                    &[
                        u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                        u.get(this, "onPresetsLater")?,
                    ],
                )?;
                u.send(u.get(this, "_presetsLater")?, "start", &[])?;
            }
            return Ok(Undefined);
        }
        u.set(this, "_presetsAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "askServer",
            &[u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESETS_FIRST",
            )?],
        )?;
        Ok(Undefined)
    }

    fn watch_maintenance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.get(this, "_maintenanceMinutes")?,
            Number(0.0),
            Comparison::Less,
        ) {
            if !u.get(this, "_maintenanceWatch")?.missing() {
                u.send(u.get(this, "_maintenanceWatch")?, "stop", &[])?;
            }
            return Ok(Undefined);
        }
        if u.get(this, "_maintenanceWatch")?.missing() {
            u.set(
                this,
                "_maintenanceWatch",
                u.construct(u.class("Timer")?, &[Number(60000.0), Number(0.0)])?,
            )?;
            u.send(
                u.get(this, "_maintenanceWatch")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER")?,
                    u.get(this, "onMaintenanceWatch")?,
                ],
            )?;
        }
        if !(u.truth(u.path(this, &["_maintenanceWatch", "running"])?)) {
            u.send(u.get(this, "_maintenanceWatch")?, "start", &[])?;
        }
        Ok(Undefined)
    }

    fn on_maintenance_watch(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "askPresets", &[])?;
        Ok(Undefined)
    }

    fn on_presets_later(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_presetsLater")?,
            "removeEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                u.get(this, "onPresetsLater")?,
            ],
        )?;
        u.set(this, "_presetsLater", Null)?;
        u.send(this, "askPresets", &[])?;
        Ok(Undefined)
    }

    fn ask_skill_build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            this,
            "askServer",
            &[u.add(&[
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "SKILL_BUILD_BASE",
                )?,
                build,
                Number(1.0),
            ])],
        )?;
        Ok(Undefined)
    }

    fn ask_skill_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        let skill = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(
            this,
            "askServer",
            &[u.add(&[
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "SKILL_ICON_BASE",
                )?,
                Number((u.number(u.plus(build, Number(1.0)))) * (1000.0)),
                skill,
            ])],
        )?;
        Ok(Undefined)
    }

    fn ask_server(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let start = Number(f64::from(u.int(Value::arg(args, 0))));
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "exe",
                &[u.text("request_players_range"), start, Number(1.0)],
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

    fn perk_step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Value::arg(args, 1);

        let mut fill: Value;
        if u.get(this, "_perkSwitch")?.missing() {
            u.set(
                this,
                "_perkSwitch",
                u.construct(
                    u.class("survarium.player.PerkSwitch")?,
                    &[u.get(this, "sendPerk")?],
                )?,
            )?;
        }
        let out = u.send(u.get(this, "_perkSwitch")?, "step", &[event, value])?;
        {
            let iteration_values = u.get(out, "fills")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                fill = u.at(iteration_values, key_of)?;
                u.send(
                    this,
                    "drawParts",
                    &[
                        u.send(u.get(this, "_guesses")?, "server", &[Number(1.0), fill])?,
                        Flag(true),
                    ],
                )?;
            }
        }
        if u.truth(u.get(out, "tell")?) {
            u.send(this, "tellPerkSlots", &[])?;
        }
        if ((u.truth(u.get(out, "tell")?))
            || (u.compare(
                u.path(out, &["fills", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )))
            && (u.is(
                u.get(this, "profileItems")?,
                u.class("scaleform.clik.core.UIComponent")?,
            ))
        {
            u.send(
                u.cast(
                    u.get(this, "profileItems")?,
                    u.class("scaleform.clik.core.UIComponent")?,
                ),
                "validateNow",
                &[],
            )?;
        }
        Ok(out)
    }

    fn get_perk_switch(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_perkSwitch")?.missing() {
            u.set(
                this,
                "_perkSwitch",
                u.construct(
                    u.class("survarium.player.PerkSwitch")?,
                    &[u.get(this, "sendPerk")?],
                )?,
            )?;
        }
        u.get(this, "_perkSwitch")
    }

    fn send_perk(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let request = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            this,
            "askServer",
            &[u.plus(
                u.get(u.class("survarium.player.LocalPlayerProfile")?, "PERK_BASE")?,
                request,
            )],
        )?;
        Ok(Undefined)
    }

    fn take_perks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = u.coerce(Value::arg(args, 0), Kind::String);
        let answer = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut entry: Value;
        let mut fields: Value;
        let kits = u.list(&[]);
        {
            let iteration_values = u.send(row, "split", &[u.text(",")])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                fields = u.send(entry, "split", &[u.text(":")])?;
                if u.equals(u.get(fields, "length")?, Number(3.0)) {
                    u.send(
                        kits,
                        "push",
                        &[u.list(&[
                            Number(f64::from(u.int(u.at(fields, Number(0.0))?) as u32)),
                            u.list(&[
                                Number(f64::from(u.int(u.at(fields, Number(1.0))?))),
                                Number(f64::from(u.int(u.at(fields, Number(2.0))?))),
                            ]),
                        ])],
                    )?;
                }
            }
        }
        u.set(this, "_perks", kits)?;
        u.send(this, "perkStep", &[Number(2.0), answer])?;
        Ok(Undefined)
    }

    fn take_quick_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = u.coerce(Value::arg(args, 0), Kind::String);

        let mut entry: Value;
        let mut fields: Value;
        let mut order: Value;
        let kits = u.list(&[]);
        {
            let iteration_values = u.send(row, "split", &[u.text(",")])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                fields = u.send(entry, "split", &[u.text(":")])?;
                order = if u.equals(u.get(fields, "length")?, Number(2.0)) {
                    u.send(
                        u.class("survarium.paperdoll.QuickOrder")?,
                        "ofCode",
                        &[Number(u.number(u.at(fields, Number(1.0))?))],
                    )?
                } else {
                    Null
                };
                if !order.missing() {
                    u.send(
                        kits,
                        "push",
                        &[u.list(&[
                            Number(f64::from(u.int(u.at(fields, Number(0.0))?) as u32)),
                            order,
                        ])],
                    )?;
                }
            }
        }
        u.set(this, "_quickKeys", kits)?;
        u.send(
            this,
            "tellQuickKeys",
            &[Number(f64::from(u.int(u.get(this, "_profileId")?) as u32))],
        )?;
        Ok(Undefined)
    }

    fn tell_quick_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let doll = u.cast(
            u.get(this, "profileItems")?,
            u.class("survarium.paperdoll.PaperDollBase")?,
        );
        if doll.missing() {
            return Ok(Undefined);
        }
        let mut at = Number(0.0);
        while u.compare(
            at,
            u.path(this, &["_quickKeys", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.at(u.at(u.get(this, "_quickKeys")?, at)?, Number(0.0))?,
                kit,
            ) {
                u.send(
                    doll,
                    "quickKeys",
                    &[
                        u.at(u.at(u.get(this, "_quickKeys")?, at)?, Number(1.0))?,
                        u.send(this, "quickKeysAsker", &[at, kit])?,
                    ],
                )?;
                return Ok(Undefined);
            }
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        u.send(doll, "quickKeys", &[Null, Null])?;
        Ok(Undefined)
    }

    fn quick_keys_asker_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let code = Number(u.number(Value::arg(args, 0)));

        let mut held: Value;
        let order = u.send(
            u.class("survarium.paperdoll.QuickOrder")?,
            "ofCode",
            &[code],
        )?;
        if order.missing() {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.path(outer, &["self", "_quickKeys"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                held = u.at(iteration_values, key_of)?;
                if u.equals(u.at(held, Number(0.0))?, u.get(outer, "kit")?) {
                    u.put(held, Number(1.0), order)?;
                }
            }
        }
        u.send(
            u.get(outer, "self")?,
            "askServer",
            &[u.add(&[
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "QUICK_KEYS_BASE",
                )?,
                Number(
                    (u.number(u.get(outer, "at")?))
                        * (u.number(u.get(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            "QUICK_KEYS_KIT",
                        )?)),
                ),
                Number(f64::from(u.int(code))),
            ])],
        )?;
        Ok(Undefined)
    }

    fn quick_keys_asker(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("at", Number(f64::from(u.int(Value::arg(args, 0))))),
            ("kit", Number(f64::from(u.int(Value::arg(args, 1)) as u32))),
            ("self", Null),
        ]);
        u.set(scope, "self", this)?;
        Ok(u.bind(scope, quick_keys_asker_callback))
    }

    fn tell_perk_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let doll = u.cast(
            u.get(this, "profileItems")?,
            u.class("survarium.player.LocalPaperDoll")?,
        );
        if doll.missing() {
            return Ok(Undefined);
        }
        let at = Number(f64::from(u.int(u.send(this, "perkKit", &[])?)));
        u.send(
            doll,
            "perkSlots",
            &[
                Number(f64::from(u.int(u.get(this, "_profileId")?) as u32)),
                if u.compare(at, Number(0.0), Comparison::GreaterEqual) {
                    u.at(u.at(u.get(this, "_perks")?, at)?, Number(1.0))?
                } else {
                    u.list(&[Number(0.0), Number(0.0)])
                },
                u.get(this, "askPerkSlot")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn perk_kit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_perks", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.at(u.at(u.get(this, "_perks")?, i)?, Number(0.0))?,
                Number(f64::from(u.int(u.get(this, "_profileId")?) as u32)),
            ) {
                return Ok(Number(f64::from(u.int(i))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn ask_perk_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let perk = Number(f64::from(u.int(Value::arg(args, 0))));
        let state = Number(f64::from(u.int(Value::arg(args, 1))));

        let at = Number(f64::from(u.int(u.send(this, "perkKit", &[])?)));
        if (u.compare(at, Number(0.0), Comparison::Less))
            || (!(u.truth(u.get(
                u.send(
                    this,
                    "perkStep",
                    &[
                        Number(0.0),
                        u.record(&[
                            (
                                "request",
                                u.add(&[
                                    Number((u.number(at)) * (10.0)),
                                    Number((u.number(perk)) * (2.0)),
                                    state,
                                ]),
                            ),
                            (
                                "kit",
                                Number(f64::from(u.int(u.get(this, "_profileId")?) as u32)),
                            ),
                        ]),
                    ],
                )?,
                "accepted",
            )?)))
        {
            return Ok(Flag(false));
        }
        if u.get(this, "_perkWait")?.missing() {
            u.set(
                this,
                "_perkWait",
                u.construct(u.class("Timer")?, &[Number(3000.0), Number(1.0)])?,
            )?;
            u.send(
                u.get(this, "_perkWait")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "onPerkWait")?,
                ],
            )?;
        }
        u.send(u.get(this, "_perkWait")?, "reset", &[])?;
        u.send(u.get(this, "_perkWait")?, "start", &[])?;
        Ok(Flag(true))
    }

    fn on_perk_wait(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "perkStep", &[Number(3.0), Null])?;
        Ok(Undefined)
    }

    fn take_presets(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut name: Value;
        let mut entries: Value;
        let mut k: Value;
        let mut pair: Value;
        let mut perk_done: Value;
        let mut f: Value;
        let mut at: Value;

        let head = u.send(
            u.string(u.get(u.at(rows, Number(0.0))?, "nickname")?),
            "split",
            &[u.text(";")],
        )?;
        if (!u.equals(u.at(head, Number(0.0))?, u.text("P2")))
            || (!u.equals(u.at(head, Number(1.0))?, u.text("L")))
        {
            return Ok(Undefined);
        }
        let active = Number(f64::from(
            u.int(Number((f64::from(u.int(u.at(head, Number(4.0))?))) - (1.0))),
        ));
        u.set(
            this,
            "_blocks",
            Number(f64::from(u.int(u.at(head, Number(5.0))?))),
        )?;
        u.set(this, "_reasonsKnown", Flag(true))?;
        u.set(
            this,
            "_maintenanceMinutes",
            if u.compare(u.get(head, "length")?, Number(6.0), Comparison::Greater) {
                Number(f64::from(u.int(u.at(head, Number(6.0))?)))
            } else {
                Number(-1.0)
            },
        )?;
        u.send(this, "watchMaintenance", &[])?;
        if (u.compare(active, Number(0.0), Comparison::GreaterEqual))
            && (u.compare(
                active,
                u.get(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "PRESET_COUNT",
                )?,
                Comparison::Less,
            ))
        {
            u.set(this, "_presetAt", active)?;
        }
        let uses = u.record(&[]);
        let build_rows = u.list(&[]);
        let mut i = Number(f64::from(u.int(Number(1.0))));

        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            name = u.coerce(u.string(u.get(u.at(rows, i)?, "nickname")?), Kind::String);
            if u.equals(u.send(name, "indexOf", &[u.text("U;")])?, Number(0.0)) {
                entries = u.send(
                    u.send(name, "substr", &[Number(2.0)])?,
                    "split",
                    &[u.text(",")],
                )?;
                k = Number(0.0);

                while u.compare(k, u.get(entries, "length")?, Comparison::Less) {
                    u.iteration()?;
                    pair = u.send(u.string(u.at(entries, k)?), "split", &[u.text(":")])?;
                    if u.equals(u.get(pair, "length")?, Number(2.0)) {
                        u.put(
                            uses,
                            u.string(Number(f64::from(u.int(u.at(pair, Number(0.0))?) as u32))),
                            Number(f64::from(u.int(u.at(pair, Number(1.0))?))),
                        )?;
                    }
                    k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if ((u.equals(
                u.send(
                    name,
                    "indexOf",
                    &[u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "SKILL_BUILD_ROW",
                    )?],
                )?,
                Number(0.0),
            )) || (u.equals(
                u.send(
                    name,
                    "indexOf",
                    &[u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "SET_RANKS_ROW",
                    )?],
                )?,
                Number(0.0),
            ))) || (u.equals(
                u.send(
                    name,
                    "indexOf",
                    &[u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "SET_POINTS_ROW",
                    )?],
                )?,
                Number(0.0),
            )) {
                u.send(build_rows, "push", &[name])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.equals(
                u.send(
                    name,
                    "indexOf",
                    &[u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "QUICK_KEYS_ROW",
                    )?],
                )?,
                Number(0.0),
            ) {
                u.send(
                    this,
                    "takeQuickKeys",
                    &[u.send(
                        name,
                        "substr",
                        &[u.path(
                            u.class("survarium.player.LocalPlayerProfile")?,
                            &["QUICK_KEYS_ROW", "length"],
                        )?],
                    )?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.equals(
                u.send(
                    name,
                    "indexOf",
                    &[u.get(u.class("survarium.player.LocalPlayerProfile")?, "PERKS_ROW")?],
                )?,
                Number(0.0),
            ) {
                perk_done = Number(f64::from(
                    u.int(Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
                ));
                u.send(
                    this,
                    "takePerks",
                    &[
                        u.send(
                            name,
                            "substr",
                            &[u.path(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                &["PERKS_ROW", "length"],
                            )?],
                        )?,
                        if (u.equals(
                            perk_done,
                            u.get(u.class("survarium.player.LocalPlayerProfile")?, "PERK_SET")?,
                        )) || (u.equals(
                            perk_done,
                            u.get(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "PERK_REFUSED",
                            )?,
                        )) {
                            Number(f64::from(u.int(u.at(head, Number(3.0))?)))
                        } else {
                            Number(-1.0)
                        },
                    ],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            f = u.send(name, "split", &[u.text(";")])?;
            at = Number(f64::from(
                u.int(Number((f64::from(u.int(u.at(f, Number(0.0))?))) - (1.0))),
            ));
            if ((u.compare(at, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(
                    at,
                    u.get(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "PRESET_COUNT",
                    )?,
                    Comparison::Less,
                )))
                && (u.compare(u.get(f, "length")?, Number(3.0), Comparison::GreaterEqual))
            {
                u.put(
                    u.get(this, "_presets")?,
                    at,
                    u.record(&[
                        ("known", Flag(true)),
                        ("saved", Flag(u.equals(u.at(f, Number(1.0))?, u.text("1")))),
                        ("level", Number(f64::from(u.int(u.at(f, Number(2.0))?)))),
                        (
                            "build",
                            if u.compare(u.get(f, "length")?, Number(3.0), Comparison::Greater) {
                                Number((f64::from(u.int(u.at(f, Number(3.0))?))) - (1.0))
                            } else {
                                Number(0.0)
                            },
                        ),
                    ]),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let answered = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
        ));
        u.send(
            u.class("survarium.char.SkillBuilds")?,
            "take",
            &[
                u.send(
                    u.class("survarium.char.SkillBuilds")?,
                    "parseRows",
                    &[build_rows],
                )?,
                Number(f64::from(u.int(u.get(
                    u.at(u.get(this, "_presets")?, u.get(this, "_presetAt")?)?,
                    "build",
                )?))),
                answered,
                Number((f64::from(u.int(u.at(head, Number(3.0))?))) - (1.0)),
            ],
        )?;
        u.set(this, "_usesServer", uses)?;
        let badges = u.send(this, "showUses", &[])?;
        if !u.get(this, "_playerInventory")?.missing() {
            u.send(
                u.get(this, "_playerInventory")?,
                "redrawItems",
                &[badges, Flag(false)],
            )?;
        }
        u.set(this, "_presetsSeen", Flag(true))?;
        if !u.get(this, "_presetsRetry")?.missing() {
            u.send(u.get(this, "_presetsRetry")?, "stop", &[])?;
        }
        let done = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
        ));
        if ((u.equals(
            done,
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_CHOSEN",
            )?,
        )) || (u.equals(
            done,
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_REFUSED",
            )?,
        ))) || (u.compare(
            Number(
                (u.number(u.builtin(Builtin::Time, &[])?))
                    - (u.number(u.get(this, "_presetPendingAt")?)),
            ),
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_PENDING_MS",
            )?,
            Comparison::Greater,
        )) {
            u.set(this, "_presetPending", Number(-1.0))?;
        }
        u.send(this, "showPresetTitle", &[])?;
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
                "kitsChanged",
                &[],
            )?;
        }
        if !u.get(this, "_presetList")?.missing() {
            u.send(this, "fillPresetRows", &[])?;
        }
        if u.equals(
            done,
            u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "PRESET_REFUSED",
            )?,
        ) {
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[
                    u.text("ok"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_loadout_refused")],
                    )?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PRESETS_FIRST", Number(2090000000.0))?;
        u.set(
            this,
            "PRESETS_LAST",
            u.plus(u.get(this, "PRESETS_FIRST")?, Number(99.0)),
        )?;
        u.set(
            this,
            "PRESET_CHOOSE",
            u.plus(u.get(this, "PRESETS_FIRST")?, Number(10.0)),
        )?;
        u.set(
            this,
            "PERK_BASE",
            u.plus(u.get(this, "PRESETS_FIRST")?, Number(20.0)),
        )?;
        u.set(this, "PERKS_ROW", u.text("K;"))?;
        u.set(this, "QUICK_KEYS_BASE", Number(2098000000.0))?;
        u.set(this, "QUICK_KEYS_KIT", Number(7529536.0))?;
        u.set(this, "QUICK_KEYS_ROW", u.text("Q;"))?;
        u.set(
            this,
            "SKILL_BUILD_BASE",
            u.plus(u.get(this, "PRESETS_FIRST")?, Number(50.0)),
        )?;
        u.set(this, "SKILL_BUILD_ROW", u.text("S;"))?;
        u.set(this, "SET_RANKS_ROW", u.text("T;"))?;
        u.set(this, "SET_POINTS_ROW", u.text("P;"))?;
        u.set(this, "SKILL_ICON_BASE", Number(2090100000.0))?;
        u.set(this, "PERK_SET", Number(3.0))?;
        u.set(this, "PERK_REFUSED", Number(4.0))?;
        u.set(this, "PRESET_COUNT", Number(5.0))?;
        u.set(this, "PRESET_CHOSEN", Number(1.0))?;
        u.set(this, "PRESET_REFUSED", Number(2.0))?;
        u.set(this, "ACTION_MARK", Number(2097500000.0))?;
        u.set(this, "exe", u.get(u.class("ExternalInterface")?, "call")?)?;
        u.set(
            this,
            "ITEM_ARGS",
            u.record(&[
                ("use_drop_card", u.list(&[Number(1.0)])),
                ("sell_ok_clicked", u.list(&[Number(0.0)])),
                ("start_item_upgrade", u.list(&[Number(0.0)])),
                ("exit_item_upgrade", u.list(&[Number(0.0)])),
                ("item_reroll_opened", u.list(&[Number(0.0)])),
                ("reroll_item_modifier", u.list(&[Number(0.0)])),
                ("modifier_choosed", u.list(&[Number(0.0)])),
                ("craft_item", u.list(&[Number(0.0), Number(1.0)])),
                ("drop_upgrade_item", u.list(&[Number(0.0), Number(1.0)])),
                ("relocate_upgrade_item", u.list(&[Number(0.0), Number(1.0)])),
                ("srp_set_upgrade_value", u.list(&[Number(0.0), Number(1.0)])),
                ("srp_set_reticle", u.list(&[Number(0.0)])),
                ("srp_switch_form", u.list(&[Number(0.0)])),
                ("srp_rename_item", u.list(&[Number(0.0)])),
                ("start_decal_edit", u.list(&[Number(0.0), Number(1.0)])),
                ("accept_decal_edit", u.list(&[Number(0.0), Number(1.0)])),
                ("cancel_decal_edit", u.list(&[Number(0.0), Number(1.0)])),
            ]),
        )?;
        u.set(this, "TITLE_X", Number(5.0))?;
        u.set(this, "TITLE_Y", Number(5.0))?;
        u.set(this, "TITLE_W", Number(570.0))?;
        u.set(this, "TITLE_H", Number(31.0))?;
        u.set(this, "CARET_W", Number(12.0))?;
        u.set(this, "CARET_H", Number(7.0))?;
        u.set(this, "CARET_GAP", Number(10.0))?;
        u.set(this, "TITLE_SIZE", Number(24.0))?;
        u.set(
            this,
            "TITLE_TEXT_W",
            Number(
                (u.number(u.get(this, "TITLE_W")?))
                    - ((2.0)
                        * (u.number(u.add(&[
                            u.get(this, "CARET_GAP")?,
                            u.get(this, "CARET_W")?,
                            Number(12.0),
                        ])))),
            ),
        )?;
        u.set(this, "TITLE_TEXT_Y", Number(6.0))?;
        u.set(this, "TITLE_TEXT_H", Number(34.0))?;
        u.set(this, "ROW_H", Number(36.0))?;
        u.set(this, "ROW_SIZE", Number(19.0))?;
        u.set(this, "ROW_PAD", Number(16.0))?;
        u.set(this, "ROW_ICON", Number(28.0))?;
        u.set(this, "ROW_ICON_GAP", Number(8.0))?;
        u.set(this, "HOVER_ALPHA", Number(0.06))?;
        u.set(this, "PRESS_ALPHA", Number(0.11))?;
        u.set(this, "RENAME_GAP", Number(10.0))?;
        u.set(this, "RENAME_H", Number(21.0))?;
        u.set(this, "PRESET_PENDING_MS", Number(5000.0))?;
        u.set(this, "USES_KITS", Number(5.0))?;
        u.set(
            this,
            "USES_PRESETS",
            Number(
                (f64::from((1_i32).wrapping_shl(u.int(u.get(this, "USES_KITS")?) as u32))) - (1.0),
            ),
        )?;
        u.set(this, "REASONS_FALLBACK_MS", Number(10000.0))?;
        u.set(this, "SET_SOURCE", Number(1000.0))?;
        u.set(this, "BLOCK_MAINTENANCE", Number(32.0))?;
        u.set(
            this,
            "REASONS",
            u.list(&[
                u.record(&[
                    ("bit", Number(1.0)),
                    ("key", u.text("st_srp_loadout_block_locked")),
                ]),
                u.record(&[
                    ("bit", Number(2.0)),
                    ("key", u.text("st_srp_loadout_block_shared_slot")),
                ]),
                u.record(&[
                    ("bit", Number(4.0)),
                    ("key", u.text("st_srp_loadout_block_pocket_twice")),
                ]),
                u.record(&[
                    ("bit", Number(8.0)),
                    ("key", u.text("st_srp_loadout_block_ammo")),
                ]),
                u.record(&[
                    ("bit", Number(16.0)),
                    ("key", u.text("st_srp_loadout_block_weapon")),
                ]),
                u.record(&[
                    ("bit", u.get(this, "BLOCK_MAINTENANCE")?),
                    ("key", u.text("st_srp_loadout_block_maintenance")),
                ]),
            ]),
        )?;
        u.set(
            this,
            "ROMAN",
            u.list(&[
                u.text("I"),
                u.text("II"),
                u.text("III"),
                u.text("IV"),
                u.text("V"),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_weightC", Number(0.0))?;
        u.set(this, "_weightM", Number(0.0))?;
        u.set(
            this,
            "_unresolvedItems",
            u.construct(u.class("Array")?, &[])?,
        )?;
        u.set(
            this,
            "_guesses",
            u.construct(u.class("survarium.data.Guesses")?, &[])?,
        )?;
        u.set(this, "_kitDrawn", u.text(""))?;
        u.set(this, "_slotItems", u.record(&[]))?;
        u.set(this, "_slotItemsBefore", u.record(&[]))?;
        u.set(this, "_presetRows", u.list(&[]))?;
        u.set(this, "_presetRowOver", Number(-1.0))?;
        u.set(this, "_presetRowDown", Number(-1.0))?;
        u.set(this, "_titleX", Number(0.0))?;
        u.set(this, "_titleCentre", Number(0.0))?;
        u.set(this, "_presets", u.list(&[]))?;
        u.set(this, "_presetPending", Number(-1.0))?;
        u.set(this, "_presetsAskedAt", Number(-100000.0))?;
        u.set(this, "_presetUses", u.record(&[]))?;
        u.set(this, "_usesServer", u.record(&[]))?;
        u.set(this, "_perks", u.list(&[]))?;
        u.set(this, "_quickKeys", u.list(&[]))?;
        u.set(this, "_maintenanceMinutes", Number(-1.0))?;
        u.base_init(this, "survarium.controls.PlayerProfileBase", &[])?;
        u.set(u.class("survarium.player.LocalPlayerProfile")?, "me", this)?;
        u.set(
            this,
            "_playerPaperDoll",
            u.cast(
                u.get(this, "profileItems")?,
                u.class("survarium.interfaces.ILocalPaperDoll")?,
            ),
        )?;
        u.set(
            u.class("survarium.item.ItemNames")?,
            "loadoutListener",
            u.get(this, "onLoadoutNames")?,
        )?;
        Ok(Undefined)
    }
}

pub mod match_effects {
    use super::*;
    pub const MATCH_EFFECTS: Panel = Panel {
        name: "survarium.player.MatchEffects",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ARROW", Kind::String),
            Field("BETTER", Kind::String),
            Field("WORSE", Kind::String),
            Field("MAX_DECIMALS", Kind::Int),
            Field("AMMO_SLOTS", Kind::Reference),
            Method("covers", covers),
            Method("throwable", throwable),
            Field("ROUND_FULL_RANGE", Kind::Int),
            Field("ROUND_MINIMUM_RANGE", Kind::Int),
            Field("ROUND_RANGE", Kind::Int),
            Field("ROUND_MINIMUM_DAMAGE", Kind::Int),
            Field("ROUND_CHAMBER_SPEED", Kind::Int),
            Method("skillLine", skill_line),
            Method("smoke", smoke),
            Method("tankBonuses", tank_bonuses),
            Method("tank", tank),
            Field("ISOLATION", Kind::Int),
            Field("PAIN_PROTECTION", Kind::Int),
            Field("HEALING", Kind::Reference),
            Field("RELOAD_BONUS", Kind::Reference),
            Field("AIM_BONUS", Kind::Reference),
            Field("SPEED_BONUS", Kind::Reference),
            Field("PAIN_DURATION", Kind::Reference),
            Method("antitoxin", antitoxin),
            Method("heals", heals),
            Method("has", has),
            Method("changed", changed),
            Method("change", change),
            Method("verdict", verdict),
            Method("decimalsFor", decimals_for),
        ],
        instance: &[
            Field("_kit", Kind::Reference),
            Field("_armour", Kind::Reference),
            Field("_rounds", Kind::Reference),
            Method("roundOf", round_of),
            Method("roundLine", round_line),
            Method("roundFactor", round_factor),
            Method("roundChamber", round_chamber),
            Method("stat", stat),
            Method("medicine", medicine),
            Method("medicineSkillLines", medicine_skill_lines),
            Method("technicalSkillLines", technical_skill_lines),
            Method("thrown", thrown),
            Method("isolation", isolation),
            Method("weaponMovement", weapon_movement),
            Method("sum", sum),
            Method("factor", factor),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn covers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(!item.missing());
            if !u.truth(test) {
                test
            } else {
                {
                    let test = {
                        let test = {
                            let test = {
                                let test = u.get(item, "isWeapon")?;
                                if u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(u.get(item, "category")?, Number(10.0)))
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                u.send(this, "throwable", &[item])?
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            u.send(this, "has", &[item, u.get(this, "ISOLATION")?])?
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        u.send(this, "tank", &[item])?
                    }
                }
            }
        })))
    }

    fn throwable(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.equals(u.get(item, "category")?, Number(24.0)));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(item, "category")?, Number(11.0)))
            }
        })))
    }

    fn round_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut round: Value;
        {
            let iteration_values = u.get(this, "_rounds")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                round = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if u.truth(u.send(
                    u.class("survarium.item.ItemFactory")?,
                    "getPair",
                    &[weapon, round],
                )?) {
                    return Ok(u.record(&[
                        ("id", round),
                        (
                            "properties",
                            u.get(
                                u.send(
                                    u.send(
                                        u.class("survarium.data.ItemDescriptor")?,
                                        "getItemDescriptor",
                                        &[u.text("InventoryItems")],
                                    )?,
                                    "getItemDescription",
                                    &[round],
                                )?,
                                "item_properties",
                            )?,
                        ),
                    ]));
                }
            }
        }
        Ok(Null)
    }

    fn round_line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut prop: Value;
        let round = u.send(this, "roundOf", &[u.get(item, "dictId")?])?;
        if round.missing() {
            return Ok(Number(f64::NAN));
        }
        {
            let iteration_values = u.get(round, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if (u.equals(u.get(prop, "prop_id")?, id))
                    && (u.truth(u.builtin(
                        Builtin::IsFinite,
                        &[u.send(
                            u.class("survarium.item.ModificationRolls")?,
                            "value",
                            &[prop],
                        )?],
                    )?))
                {
                    return Ok(Number(u.number(u.send(
                        u.class("survarium.item.ModificationRolls")?,
                        "value",
                        &[prop],
                    )?)));
                }
            }
        }
        Ok(Number(f64::NAN))
    }

    fn round_factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let scale = Number(u.number(Value::arg(args, 2)));

        let line = Number(u.number(u.send(this, "roundLine", &[item, id])?));
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[line])?) {
                Number(1.0)
            } else {
                Number((u.number(line)) / (u.number(scale)))
            },
        )))
    }

    fn round_chamber(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let speed = Number(u.number(u.send(
            this,
            "roundLine",
            &[
                item,
                u.get(
                    u.class("survarium.player.MatchEffects")?,
                    "ROUND_CHAMBER_SPEED",
                )?,
            ],
        )?));
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[speed])?) {
                Number(1.0)
            } else {
                Number((1.0) / (u.number(u.plus(Number(1.0), speed))))
            },
        )))
    }

    fn stat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let value = Number(u.number(Value::arg(args, 2)));
        let range: Value;
        if u.equals(u.get(item, "category")?, Number(10.0)) {
            return Ok(Number(u.number(u.send(
                this,
                "medicine",
                &[item, prop_id, value],
            )?)));
        }
        if u.truth(u.send(
            u.class("survarium.player.MatchEffects")?,
            "throwable",
            &[item],
        )?) {
            return Ok(Number(u.number(u.send(
                this,
                "thrown",
                &[prop_id, value],
            )?)));
        }
        if !(u.truth(u.get(item, "isWeapon")?)) {
            return Ok(Number(u.number(
                if u.equals(
                    prop_id,
                    u.get(u.class("survarium.player.MatchEffects")?, "ISOLATION")?,
                ) {
                    u.send(this, "isolation", &[value])?
                } else {
                    value
                },
            )));
        }
        {
            let case_value = prop_id;
            let choice = if case_value == Number(133.0) {
                0
            } else if case_value == Number(138.0) {
                1
            } else if case_value == Number(162.0) {
                2
            } else if case_value == Number(160.0) {
                3
            } else if case_value == Number(139.0) {
                4
            } else if case_value == Number(140.0) {
                5
            } else if case_value == Number(141.0) {
                6
            } else if case_value == Number(142.0) {
                7
            } else if case_value == Number(143.0) {
                8
            } else if case_value == Number(146.0) {
                9
            } else if case_value == Number(147.0) {
                10
            } else if case_value == Number(148.0) {
                11
            } else if case_value == Number(149.0) {
                12
            } else if case_value == Number(150.0) {
                13
            } else if case_value == Number(151.0) {
                14
            } else if case_value == Number(152.0) {
                15
            } else if case_value == Number(153.0) {
                16
            } else {
                17
            };
            if choice == 0 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(49.0)])?)),
                ));
            }
            if choice <= 2 {
                return Ok(Number(
                    (u.number(value)) / (u.number(u.send(this, "factor", &[Number(13.0)])?)),
                ));
            }
            if choice <= 3 {
                return Ok(Number(
                    ((u.number(value)) * (u.number(u.send(this, "roundChamber", &[item])?)))
                        / (u.number(u.send(this, "factor", &[Number(21.0)])?)),
                ));
            }
            if choice <= 5 {
                range = Number(u.number(u.send(
                    this,
                    "roundLine",
                    &[
                        item,
                        if u.equals(prop_id, Number(139.0)) {
                            u.get(
                                u.class("survarium.player.MatchEffects")?,
                                "ROUND_FULL_RANGE",
                            )?
                        } else {
                            u.get(
                                u.class("survarium.player.MatchEffects")?,
                                "ROUND_MINIMUM_RANGE",
                            )?
                        },
                    ],
                )?));
                return Ok(Number(
                    (u.number(value))
                        * (u.number(if u.truth(u.builtin(Builtin::IsNan, &[range])?) {
                            u.send(
                                this,
                                "roundFactor",
                                &[
                                    item,
                                    u.get(
                                        u.class("survarium.player.MatchEffects")?,
                                        "ROUND_RANGE",
                                    )?,
                                    Number(100.0),
                                ],
                            )?
                        } else {
                            Number((u.number(range)) / (100.0))
                        })),
                ));
            }
            if choice <= 6 {
                return Ok(Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(1.0),
                        Number(
                            (u.number(value))
                                * (u.number(u.send(
                                    this,
                                    "roundFactor",
                                    &[
                                        item,
                                        u.get(
                                            u.class("survarium.player.MatchEffects")?,
                                            "ROUND_MINIMUM_DAMAGE",
                                        )?,
                                        Number(100.0),
                                    ],
                                )?)),
                        ),
                    ],
                )?)));
            }
            if choice <= 8 {
                return Ok(Number(
                    (u.number(value)) / (u.number(u.send(this, "factor", &[Number(22.0)])?)),
                ));
            }
            if choice <= 14 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(18.0)])?)),
                ));
            }
            if choice <= 15 {
                return Ok(Number(
                    ((u.number(value)) * (u.number(u.send(this, "factor", &[Number(56.0)])?)))
                        * (u.number(u.send(this, "factor", &[Number(0.0)])?)),
                ));
            }
            if choice <= 16 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(0.0)])?)),
                ));
            }
            if choice <= 17 {
                return Ok(Number(u.number(value)));
            }
        }
        Ok(Undefined)
    }

    fn medicine(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let value = Number(u.number(Value::arg(args, 2)));

        let painkiller = Number(f64::from(u.int(if u.get(this, "_kit")?.missing() {
            Number(0.0)
        } else {
            u.path(this, &["_kit", "painkillerRank"])?
        })));
        let bandaging = Number(f64::from(u.int(if u.get(this, "_kit")?.missing() {
            Number(0.0)
        } else {
            u.path(this, &["_kit", "bandagingRank"])?
        })));
        {
            let case_value = prop_id;
            let choice = if case_value == Number(19.0) {
                0
            } else if case_value == Number(18.0) {
                1
            } else if case_value
                == u.get(u.class("survarium.player.MatchEffects")?, "PAIN_PROTECTION")?
            {
                2
            } else if case_value == Number(13.0) {
                3
            } else if case_value == Number(135.0) {
                4
            } else if case_value == Number(136.0) {
                5
            } else if case_value == Number(137.0) {
                6
            } else {
                7
            };
            if choice == 0 {
                return Ok(Number(
                    ((u.number(value)) * (u.number(u.send(this, "factor", &[Number(33.0)])?)))
                        * (u.number(
                            if u.truth(u.send(
                                u.class("survarium.player.MatchEffects")?,
                                "heals",
                                &[item],
                            )?) {
                                Number((1.0) - ((u.number(bandaging)) * (0.05)))
                            } else {
                                Number(1.0)
                            },
                        )),
                ));
            }
            if choice <= 1 {
                return Ok(Number(u.number(
                    if u.truth(u.send(
                        u.class("survarium.player.MatchEffects")?,
                        "has",
                        &[
                            item,
                            u.get(u.class("survarium.player.MatchEffects")?, "PAIN_PROTECTION")?,
                        ],
                    )?) {
                        u.plus(
                            value,
                            u.at(
                                u.get(u.class("survarium.player.MatchEffects")?, "PAIN_DURATION")?,
                                painkiller,
                            )?,
                        )
                    } else {
                        value
                    },
                )));
            }
            if choice <= 2 {
                return Ok(Number(
                    (100.0)
                        - (((100.0) - (u.number(value)))
                            * (u.number(u.send(this, "factor", &[Number(58.0)])?))),
                ));
            }
            if choice <= 6 {
                return Ok(Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(100.0),
                        Number(
                            (u.number(value))
                                * (u.number(u.send(this, "factor", &[Number(57.0)])?)),
                        ),
                    ],
                )?)));
            }
            if choice <= 7 {
                return Ok(Number(u.number(value)));
            }
        }
        Ok(Undefined)
    }

    fn medicine_skill_lines(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let lines = u.list(&[]);
        if (u.get(this, "_kit")?.missing()) || (!u.equals(u.get(item, "category")?, Number(10.0))) {
            return Ok(lines);
        }
        if u.truth(u.send(
            u.class("survarium.player.MatchEffects")?,
            "has",
            &[
                item,
                u.get(u.class("survarium.player.MatchEffects")?, "PAIN_PROTECTION")?,
            ],
        )?) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_sprint_stamina"),
                    Number((1.0) - ((u.number(u.path(this, &["_kit", "numbLegsRank"])?)) * (0.2))),
                    Flag(false),
                ],
            )?;
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_hit_slow"),
                    Number(
                        (1.0) - ((u.number(u.path(this, &["_kit", "unflinchingRank"])?)) * (0.1)),
                    ),
                    Flag(false),
                ],
            )?;
        }
        if u.truth(u.send(
            u.class("survarium.player.MatchEffects")?,
            "antitoxin",
            &[item],
        )?) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_reload_speed"),
                    u.plus(
                        Number(1.0),
                        u.at(
                            u.get(u.class("survarium.player.MatchEffects")?, "RELOAD_BONUS")?,
                            u.path(this, &["_kit", "concentrationRank"])?,
                        )?,
                    ),
                    Flag(true),
                ],
            )?;
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_aim_time"),
                    Number(
                        (1.0)
                            - (u.number(u.at(
                                u.get(u.class("survarium.player.MatchEffects")?, "AIM_BONUS")?,
                                u.path(this, &["_kit", "sharpEyeRank"])?,
                            )?)),
                    ),
                    Flag(false),
                ],
            )?;
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_movement_speed"),
                    u.plus(
                        Number(1.0),
                        u.at(
                            u.get(u.class("survarium.player.MatchEffects")?, "SPEED_BONUS")?,
                            u.path(this, &["_kit", "fleetFootRank"])?,
                        )?,
                    ),
                    Flag(true),
                ],
            )?;
        }
        if u.truth(u.send(u.class("survarium.player.MatchEffects")?, "heals", &[item])?) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_medicine_crouched_healing"),
                    u.plus(
                        Number(1.0),
                        Number((u.number(u.path(this, &["_kit", "takeCoverRank"])?)) * (0.1)),
                    ),
                    Flag(true),
                ],
            )?;
        }
        Ok(lines)
    }

    fn skill_line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let lines = Value::arg(args, 0);
        let key = u.coerce(Value::arg(args, 1), Kind::String);
        let factor = Number(u.number(Value::arg(args, 2)));
        let higher_is_better = Flag(u.truth(Value::arg(args, 3)));
        if !u.equals(factor, Number(1.0)) {
            u.send(
                lines,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[key],
                        )?,
                    ),
                    ("before", Number(100.0)),
                    ("after", Number((100.0) * (u.number(factor)))),
                    ("higherIsBetter", higher_is_better),
                ])],
            )?;
        }
        Ok(Undefined)
    }

    fn technical_skill_lines(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let toxic: Value;
        let rearm: Value;
        let lines = u.list(&[]);
        if u.get(this, "_kit")?.missing() {
            return Ok(lines);
        }
        let rank = u.path(this, &["_kit", "technicalRank"])?;
        if u.truth(u.send(u.class("survarium.player.MatchEffects")?, "smoke", &[item])?) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_technical_smoke_duration"),
                    u.plus(
                        Number(1.0),
                        Number((0.1) * (u.number(u.call(rank, &[Number(402.0)])?))),
                    ),
                    Flag(true),
                ],
            )?;
            toxic = Number(u.number(u.at(
                u.list(&[Number(0.0), Number(5.0), Number(6.0), Number(7.0)]),
                u.call(rank, &[Number(441.0)])?,
            )?));
            if u.compare(toxic, Number(0.0), Comparison::Greater) {
                u.send(
                    lines,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_technical_toxic_damage")],
                            )?,
                        ),
                        ("before", Number(0.0)),
                        ("after", toxic),
                        ("higherIsBetter", Flag(true)),
                        (
                            "postfix",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_technical_per_second")],
                            )?,
                        ),
                    ])],
                )?;
            }
        } else if u.equals(u.get(item, "category")?, Number(24.0)) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_technical_friendly_blast"),
                    Number((1.0) - ((0.25) * (u.number(u.call(rank, &[Number(404.0)])?)))),
                    Flag(false),
                ],
            )?;
        }
        if u.equals(u.get(item, "category")?, Number(11.0)) {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_technical_disarm_speed"),
                    u.plus(
                        Number(1.0),
                        Number((0.15) * (u.number(u.call(rank, &[Number(411.0)])?))),
                    ),
                    Flag(true),
                ],
            )?;
            rearm = Number(f64::from(u.int(u.at(
                u.list(&[Number(0.0), Number(30.0), Number(20.0)]),
                u.call(rank, &[Number(433.0)])?,
            )?)));
            if u.compare(rearm, Number(0.0), Comparison::Greater) {
                u.send(
                    lines,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_technical_rearm")],
                            )?,
                        ),
                        ("before", Number(0.0)),
                        ("after", rearm),
                        ("higherIsBetter", Flag(false)),
                        (
                            "postfix",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_medical_seconds")],
                            )?,
                        ),
                    ])],
                )?;
            }
        }
        if u.truth(u.send(u.class("survarium.player.MatchEffects")?, "tank", &[item])?)
            && u.compare(
                u.call(rank, &[Number(442.0)])?,
                Number(0.0),
                Comparison::Greater,
            )
        {
            u.send(
                u.class("survarium.player.MatchEffects")?,
                "skillLine",
                &[
                    lines,
                    u.text("st_srp_technical_oxygen_rush"),
                    Number(1.1),
                    Flag(true),
                ],
            )?;
        }
        Ok(lines)
    }

    fn smoke(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.equals(u.get(item, "category")?, Number(24.0)));
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.send(this, "has", &[item, Number(1.0)])?)))
            }
        })))
    }

    fn tank_bonuses(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let bonuses = u.list(&[]);
        if (item.missing()) || (!(u.truth(u.send(this, "tank", &[item])?))) {
            return Ok(bonuses);
        }
        let limit = Number(f64::from(u.int(
            if (u.compare(
                u.get(item, "itemLevel")?,
                Number(1.0),
                Comparison::GreaterEqual,
            )) && (u.compare(
                u.get(item, "itemLevel")?,
                Number(6.0),
                Comparison::LessEqual,
            )) {
                Number(1.0)
            } else {
                Number(2.0)
            },
        )));
        let pockets = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                limit,
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "technicalRank",
                    &[Number(413.0)],
                )?,
            ],
        )?)));
        let size = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                limit,
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "technicalRank",
                    &[Number(414.0)],
                )?,
            ],
        )?)));
        if u.compare(pockets, Number(0.0), Comparison::Greater) {
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(3.0)),
                    ("prop_id", Number(10.0)),
                    ("value", pockets),
                ])],
            )?;
        }
        if u.compare(size, Number(0.0), Comparison::Greater) {
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(17.0)),
                    ("prop_id", Number(117.0)),
                    ("value", size),
                ])],
            )?;
        }
        let steady = Number(f64::from(u.int(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "technicalRank",
            &[Number(403.0)],
        )?)));
        if u.compare(steady, Number(0.0), Comparison::Greater) {
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(39.0)),
                    ("prop_id", Number(125.0)),
                    ("value", Number((-0.1) * (u.number(steady)))),
                ])],
            )?;
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(7.0)),
                    ("prop_id", Number(101.0)),
                    ("value", Number((-0.1) * (u.number(steady)))),
                ])],
            )?;
        }
        let deep = Number(f64::from(u.int(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "technicalRank",
            &[Number(431.0)],
        )?)));
        if u.compare(deep, Number(0.0), Comparison::Greater) {
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(16.0)),
                    ("prop_id", Number(116.0)),
                    (
                        "value",
                        u.at(
                            u.list(&[Number(0.0), Number(-0.2), Number(-0.3), Number(-0.4)]),
                            deep,
                        )?,
                    ),
                ])],
            )?;
        }
        if u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "tankContainer")?) {
            u.send(
                bonuses,
                "push",
                &[u.record(&[
                    ("icon", Number(4.0)),
                    ("prop_id", Number(9.0)),
                    ("value", Number(1.0)),
                ])],
            )?;
        }
        Ok(bonuses)
    }

    fn tank(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth(u.send(this, "has", &[item, Number(11.0)])?)))
    }

    fn thrown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Number(u.number(Value::arg(args, 1)));
        {
            let case_value = prop_id;
            let choice = if case_value == Number(1.0) {
                0
            } else if case_value == Number(132.0) {
                1
            } else if case_value == Number(167.0) {
                2
            } else if case_value == Number(23.0) {
                3
            } else if case_value == Number(169.0) {
                4
            } else {
                5
            };
            if choice <= 2 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(11.0)])?)),
                ));
            }
            if choice <= 3 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(12.0)])?)),
                ));
            }
            if choice <= 4 {
                return Ok(Number(
                    (u.number(value)) * (u.number(u.send(this, "factor", &[Number(27.0)])?)),
                ));
            }
            if choice <= 5 {
                return Ok(Number(u.number(value)));
            }
        }
        Ok(Undefined)
    }

    fn isolation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let rank = Number(f64::from(u.int(if u.get(this, "_kit")?.missing() {
            Number(0.0)
        } else {
            u.path(this, &["_kit", "resistanceRank"])?
        })));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                value,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(100.0),
                        u.plus(value, Number((u.number(rank)) * (5.0))),
                    ],
                )?,
            ],
        )?)))
    }

    fn antitoxin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let mut prop: Value;
        if !(u.truth(u.send(this, "has", &[item, Number(13.0)])?)) {
            return Ok(Flag(false));
        }
        {
            let iteration_values = u.get(item, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if (((u.equals(u.get(prop, "prop_id")?, Number(135.0)))
                    || (u.equals(u.get(prop, "prop_id")?, Number(136.0))))
                    || (u.equals(u.get(prop, "prop_id")?, Number(137.0))))
                    && (u.compare(
                        Number(u.number(u.get(prop, "prop_value")?)),
                        Number(0.0),
                        Comparison::Greater,
                    ))
                {
                    return Ok(Flag(false));
                }
            }
        }
        Ok(Flag(true))
    }

    fn heals(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let mut prop_id: Value;
        {
            let iteration_values = u.get(this, "HEALING")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop_id = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if u.truth(u.send(this, "has", &[item, prop_id])?) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn has(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let prop_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut prop: Value;
        {
            let iteration_values = u.get(item, "properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if u.equals(u.get(prop, "prop_id")?, prop_id) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn weapon_movement(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(Number(u.number(
            if (u.compare(
                u.send(this, "sum", &[Number(62.0)])?,
                Number(0.0),
                Comparison::Greater,
            )) && (u.compare(value, Number(0.0), Comparison::LessEqual))
            {
                Number(0.0)
            } else {
                value
            },
        )))
    }

    fn sum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(u.number(u.plus(
            if u.get(this, "_kit")?.missing() {
                Number(0.0)
            } else {
                u.send(u.get(this, "_kit")?, "at", &[index])?
            },
            if u.at(u.get(this, "_armour")?, index)?.missing() {
                Number(0.0)
            } else {
                u.at(u.get(this, "_armour")?, index)?
            },
        ))))
    }

    fn factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.plus(Number(1.0), u.send(this, "sum", &[index])?),
            ],
        )?)))
    }

    fn changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        Ok(Flag(!u.equals(
            u.send(
                u.class("survarium.Util")?,
                "fixed",
                &[before, u.get(this, "MAX_DECIMALS")?],
            )?,
            u.send(
                u.class("survarium.Util")?,
                "fixed",
                &[after, u.get(this, "MAX_DECIMALS")?],
            )?,
        )))
    }

    fn change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        let decimals = Number(f64::from(u.int(Value::arg(args, 2))));

        let digits = Number(f64::from(u.int(u.send(
            this,
            "decimalsFor",
            &[before, after, decimals],
        )?)));
        Ok(u.coerce(
            u.add(&[
                u.send(u.class("survarium.Util")?, "fixed", &[before, digits])?,
                u.get(this, "ARROW")?,
                u.send(u.class("survarium.Util")?, "fixed", &[after, digits])?,
            ]),
            Kind::String,
        ))
    }

    fn verdict(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        let higher_is_better = Flag(u.truth(Value::arg(args, 2)));
        Ok(u.coerce(
            if u.equals(
                Flag(u.compare(after, before, Comparison::Greater)),
                higher_is_better,
            ) {
                u.get(this, "BETTER")?
            } else {
                u.get(this, "WORSE")?
            },
            Kind::String,
        ))
    }

    fn decimals_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(u.number(Value::arg(args, 0)));
        let after = Number(u.number(Value::arg(args, 1)));
        let decimals = Number(f64::from(u.int(Value::arg(args, 2))));

        let mut digits = Number(f64::from(u.int(decimals)));

        while (u.compare(digits, u.get(this, "MAX_DECIMALS")?, Comparison::Less))
            && (u.equals(
                u.send(u.class("survarium.Util")?, "fixed", &[before, digits])?,
                u.send(u.class("survarium.Util")?, "fixed", &[after, digits])?,
            ))
        {
            u.iteration()?;
            digits = Number(f64::from(u.int(Number((u.number(digits)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(digits))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ARROW", u.text(" -> "))?;
        u.set(this, "BETTER", u.text("better"))?;
        u.set(this, "WORSE", u.text("worse"))?;
        u.set(this, "MAX_DECIMALS", Number(6.0))?;
        u.set(
            this,
            "AMMO_SLOTS",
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
        u.set(this, "ROUND_FULL_RANGE", Number(204.0))?;
        u.set(this, "ROUND_MINIMUM_RANGE", Number(205.0))?;
        u.set(this, "ROUND_RANGE", Number(164.0))?;
        u.set(this, "ROUND_MINIMUM_DAMAGE", Number(176.0))?;
        u.set(this, "ROUND_CHAMBER_SPEED", Number(191.0))?;
        u.set(this, "ISOLATION", Number(8.0))?;
        u.set(this, "PAIN_PROTECTION", Number(17.0))?;
        u.set(
            this,
            "HEALING",
            u.list(&[Number(13.0), Number(135.0), Number(136.0), Number(137.0)]),
        )?;
        u.set(
            this,
            "RELOAD_BONUS",
            u.list(&[Number(0.0), Number(0.1), Number(0.15), Number(0.2)]),
        )?;
        u.set(
            this,
            "AIM_BONUS",
            u.list(&[Number(0.0), Number(0.12), Number(0.15), Number(0.18)]),
        )?;
        u.set(
            this,
            "SPEED_BONUS",
            u.list(&[Number(0.0), Number(0.03), Number(0.04), Number(0.05)]),
        )?;
        u.set(
            this,
            "PAIN_DURATION",
            u.list(&[Number(0.0), Number(5.0), Number(6.0), Number(7.0)]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);
        let items = Value::arg(args, 1);

        let mut item: Value;
        let mut slot: Value;
        let mut modifier: Value;
        let mut prop: Value;
        let mut index: Value;
        let mut amount: Value;
        u.set(this, "_armour", u.record(&[]))?;
        u.set(this, "_rounds", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_kit", kit)?;
        let by_slot = u.record(&[]);
        {
            let iteration_values = items;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                if (!item.missing())
                    && (u.compare(
                        u.send(
                            u.get(u.class("survarium.player.MatchEffects")?, "AMMO_SLOTS")?,
                            "indexOf",
                            &[Number(f64::from(u.int(u.get(item, "slotId")?)))],
                        )?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ))
                {
                    u.put(
                        by_slot,
                        u.get(item, "slotId")?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    )?;
                }
            }
        }
        {
            let iteration_values =
                u.get(u.class("survarium.player.MatchEffects")?, "AMMO_SLOTS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if u.at(by_slot, slot)? != Undefined {
                    u.send(u.get(this, "_rounds")?, "push", &[u.at(by_slot, slot)?])?;
                }
            }
        }
        {
            let iteration_values = items;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                if ((item.missing())
                    || (u.compare(u.get(item, "slotId")?, Number(0.0), Comparison::Less)))
                    || (u.compare(u.get(item, "slotId")?, Number(6.0), Comparison::Greater))
                {
                    continue;
                }
                {
                    let iteration_values = u.get(item, "modifiers")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        modifier = u.at(iteration_values, key_of)?;
                        if modifier.missing() {
                            continue;
                        }
                        {
                            let iteration_values = u.get(modifier, "props")?;
                            for key_of in u.keys(iteration_values)? {
                                u.iteration()?;
                                prop = u.at(iteration_values, key_of)?;
                                index = u.at(
                                    u.get(
                                        u.class("survarium.constants.PlayerModifier")?,
                                        "BY_ARMOUR_PROPERTY",
                                    )?,
                                    u.get(prop, "prop_id")?,
                                )?;
                                amount = Number(u.number(u.send(
                                    u.class("survarium.item.ModificationRolls")?,
                                    "value",
                                    &[prop],
                                )?));
                                if (index == Undefined)
                                    || (!(u.truth(u.builtin(Builtin::IsFinite, &[amount])?)))
                                {
                                    continue;
                                }
                                u.put(
                                    u.get(this, "_armour")?,
                                    index,
                                    u.plus(
                                        if u.at(u.get(this, "_armour")?, index)?.missing() {
                                            Number(0.0)
                                        } else {
                                            u.at(u.get(this, "_armour")?, index)?
                                        },
                                        amount,
                                    ),
                                )?;
                            }
                        }
                    }
                }
            }
        }
        Ok(Undefined)
    }
}

pub mod perk_slot_mark {
    use super::*;
    pub const PERK_SLOT_MARK: Panel = Panel {
        name: "survarium.player.PerkSlotMark",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("CONTAINER", Kind::Int),
            Field("WEAPON", Kind::Int),
            Field("NONE", Kind::Int),
            Field("TAKEN", Kind::Int),
            Field("DECLINED", Kind::Int),
            Field("DISPLACED", Kind::String),
            Field("FADE_MS", Kind::Number),
            Method("rightClick", right_click),
            Method("toward", toward),
            Method("ease", ease),
            Method("glow", glow),
        ],
        instance: &[
            Field("_perk", Kind::Int),
            Field("_shown", Kind::Int),
            Field("_slot", Kind::Reference),
            Field("_w", Kind::Number),
            Field("_h", Kind::Number),
            Field("_holds", Kind::Boolean),
            Field("_closing", Kind::Reference),
            Field("_closingHolds", Kind::Boolean),
            Field("_rest", Kind::Reference),
            Field("_lift", Kind::Reference),
            Field("_show", Kind::Reference),
            Field("_over", Kind::Number),
            Field("_overWanted", Kind::Boolean),
            Field("_frameAt", Kind::Int),
            Field("_tip", Kind::Reference),
            Field("_ask", Kind::Reference),
            Read("slot", get_slot),
            Read("closingSlot", get_closing_slot),
            Method("closing", closing),
            Read("shown", get_shown),
            Method("told", told),
            Field("mayClick", Kind::Reference),
            Method("place", place),
            Method("hover", hover),
            Method("slotClicked", slot_clicked),
            Method("blockedClicked", blocked_clicked),
            Method("skillName", skill_name),
            Method("label", label),
            Method("hint", hint),
            Method("onClick", on_click),
            Method("onOver", on_over),
            Method("onOut", on_out),
            Method("takesMouse", takes_mouse),
            Method("allRound", all_round),
            Method("clicked", clicked),
            Method("show", show),
            Method("fade", fade),
            Method("onFrame", on_frame),
            Method("apply", apply),
            Method("drawLooks", draw_looks),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_slot")
    }

    fn get_closing_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_closing")
    }

    fn closing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let holds = Flag(u.truth(Value::arg(args, 1)));
        u.set(this, "_closing", slot)?;
        u.set(this, "_closingHolds", {
            let test = Flag(!slot.missing());
            if !u.truth(test) { test } else { holds }
        })?;
        Ok(Undefined)
    }

    fn get_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_shown")?))))
    }

    fn told(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 1))));
        let ask = Value::arg(args, 2);
        u.set(this, "_ask", ask)?;
        u.send(
            this,
            "show",
            &[
                if (u.equals(
                    state,
                    u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                )) || (u.equals(
                    state,
                    u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
                )) {
                    state
                } else {
                    u.get(u.class("survarium.player.PerkSlotMark")?, "NONE")?
                },
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let holds = Flag(u.truth(Value::arg(args, 1)));

        u.set(this, "_slot", slot)?;
        u.set(this, "_holds", holds)?;
        if (slot.missing()) || (u.get(this, "parent")?.missing()) {
            u.set(this, "visible", Flag(false))?;
            u.send(u.get(this, "_tip")?, "hideNow", &[])?;
            return Ok(Undefined);
        }
        let at = u.send(slot, "getBounds", &[u.get(this, "parent")?])?;
        u.set(
            this,
            "x",
            u.send(u.class("Math")?, "round", &[u.get(at, "x")?])?,
        )?;
        u.set(
            this,
            "y",
            u.send(u.class("Math")?, "round", &[u.get(at, "y")?])?,
        )?;
        let w = Number(u.number(u.send(u.class("Math")?, "round", &[u.get(at, "width")?])?));
        let h = Number(u.number(u.send(u.class("Math")?, "round", &[u.get(at, "height")?])?));
        if (!u.equals(w, u.get(this, "_w")?)) || (!u.equals(h, u.get(this, "_h")?)) {
            u.set(this, "_w", w)?;
            u.set(this, "_h", h)?;
            u.send(this, "drawLooks", &[])?;
        }
        u.set(u.get(this, "_tip")?, "anchor", slot)?;
        u.set(
            u.get(this, "_tip")?,
            "tipData",
            u.record(&[("name", u.send(this, "label", &[])?)]),
        )?;
        u.set(
            this,
            "mouseEnabled",
            u.set(
                this,
                "mouseChildren",
                u.send(this, "takesMouse", &[u.get(this, "_shown")?])?,
            )?,
        )?;
        u.set(this, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn hover(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let over = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_overWanted", over)?;
        u.send(this, "fade", &[])?;
        if ((u.truth(over))
            && (!(u.truth(u.send(this, "takesMouse", &[u.get(this, "_shown")?])?))))
            && (u.truth(u.get(this, "visible")?))
        {
            u.set(
                u.get(this, "_tip")?,
                "tipData",
                u.record(&[(
                    "name",
                    if u.truth(u.get(this, "_holds")?) {
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.text("st_srp_loadout_slot_skill"),
                                u.send(this, "skillName", &[])?,
                            ],
                        )?
                    } else {
                        u.send(this, "label", &[])?
                    },
                )]),
            )?;
            u.send(u.get(this, "_tip")?, "showNow", &[])?;
        } else if (!(u.truth(over)))
            || (!(u.truth(u.send(this, "takesMouse", &[u.get(this, "_shown")?])?)))
        {
            u.send(u.get(this, "_tip")?, "hideNow", &[])?;
        }
        Ok(Undefined)
    }

    fn slot_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "clicked", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn blocked_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "clicked", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn skill_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.get(this, "_perk")?,
            u.get(u.class("survarium.player.PerkSlotMark")?, "CONTAINER")?,
        ) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_artefact_522_name")],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_deep_pockets_name")],
            )?,
            Kind::String,
        ))
    }

    fn label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.send(this, "skillName", &[])?,
                u.text(" — "),
                u.send(this, "hint", &[])?,
            ]),
            Kind::String,
        ))
    }

    fn hint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let pocket = u.text("st_srp_loadout_slot_to_pocket");
        if u.equals(
            u.get(this, "_perk")?,
            u.get(u.class("survarium.player.PerkSlotMark")?, "CONTAINER")?,
        ) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[
                        if u.equals(
                            u.get(this, "_shown")?,
                            u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                        ) {
                            pocket
                        } else {
                            u.text("st_srp_loadout_slot_to_container")
                        },
                    ],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[
                    if u.equals(
                        u.get(this, "_shown")?,
                        u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                    ) {
                        u.text("st_srp_loadout_slot_to_weapon")
                    } else {
                        pocket
                    },
                ],
            )?,
            Kind::String,
        ))
    }

    fn on_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.truth(u.send(
            u.class("survarium.player.PerkSlotMark")?,
            "rightClick",
            &[e],
        )?) {
            u.send(this, "clicked", &[Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn right_click(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.is(e, u.class("scaleform.gfx.MouseEventEx")?));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.get(
                        u.cast(e, u.class("scaleform.gfx.MouseEventEx")?),
                        "buttonIdx",
                    )?,
                    Number(1.0),
                ))
            }
        })))
    }

    fn on_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "hover", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn on_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "hover", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn takes_mouse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = Flag(u.equals(
                u.get(this, "_perk")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "CONTAINER")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    state,
                    u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                ))
            }
        })))
    }

    fn all_round(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.equals(
            Flag(u.equals(
                u.get(this, "_perk")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "CONTAINER")?,
            )),
            Flag(u.equals(
                state,
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
            )),
        )))
    }

    fn clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let blocked = Flag(u.truth(Value::arg(args, 0)));

        let doll = u.cast(
            u.get(this, "parent")?,
            u.class("scaleform.clik.core.UIComponent")?,
        );
        if (((u.equals(
            u.get(this, "_shown")?,
            u.get(u.class("survarium.player.PerkSlotMark")?, "NONE")?,
        )) || (u.get(this, "_ask")?.missing()))
            || ((!doll.missing()) && (!(u.truth(u.get(doll, "enabled")?)))))
            || ((!u.get(this, "mayClick")?.missing())
                && (!(u.truth(u.send(this, "mayClick", &[])?))))
        {
            return Ok(Undefined);
        }
        if (!(u.truth(blocked)))
            && ((!(u.truth(u.get(this, "visible")?))) || (u.truth(u.get(this, "_holds")?)))
        {
            return Ok(Undefined);
        }
        let wanted = Number(f64::from(u.int(
            if u.equals(
                u.get(this, "_shown")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
            ) {
                u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?
            } else {
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?
            },
        )));
        if !(u.truth(u.send(this, "_ask", &[u.get(this, "_perk")?, wanted])?)) {
            return Ok(Undefined);
        }
        let displaced = Flag(u.truth(u.get(this, "_closingHolds")?));
        u.send(u.get(this, "_tip")?, "hideNow", &[])?;
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("sound_play"),
                    if u.truth(displaced) {
                        Number(14.0)
                    } else {
                        Number(0.0)
                    },
                ],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        if u.truth(displaced) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(u.class("survarium.player.PerkSlotMark")?, "DISPLACED")?],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0))));
        let now = Flag(u.truth(Value::arg(args, 1)));
        let mut s: Value;
        u.set(this, "_shown", state)?;
        if u.truth(now) {
            {
                let iteration_values = u.list(&[
                    u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                    u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
                ]);
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    s = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                    u.put(
                        u.get(this, "_show")?,
                        s,
                        if u.equals(s, state) {
                            Number(1.0)
                        } else {
                            Number(0.0)
                        },
                    )?;
                }
            }
            u.send(this, "apply", &[])?;
        }
        u.send(this, "fade", &[])?;
        Ok(Undefined)
    }

    fn fade(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(
            this,
            "hasEventListener",
            &[u.get(u.class("Event")?, "ENTER_FRAME")?],
        )?)) {
            u.set(this, "_frameAt", u.builtin(Builtin::Time, &[])?)?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onFrame")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut s: Value;
        let mut target: Value;

        let now = Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?)));
        let step = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    ((u.number(now)) - (u.number(u.get(this, "_frameAt")?)))
                        / (u.number(u.get(u.class("survarium.player.PerkSlotMark")?, "FADE_MS")?)),
                ),
            ],
        )?));
        u.set(this, "_frameAt", now)?;
        let mut settled = Flag(true);
        {
            let iteration_values = u.list(&[
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                s = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                target = Number(u.number(if u.equals(s, u.get(this, "_shown")?) {
                    Number(1.0)
                } else {
                    Number(0.0)
                }));
                u.put(
                    u.get(this, "_show")?,
                    s,
                    u.send(
                        u.class("survarium.player.PerkSlotMark")?,
                        "toward",
                        &[u.at(u.get(this, "_show")?, s)?, target, step],
                    )?,
                )?;
                settled = Flag(u.truth({
                    let test = settled;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.at(u.get(this, "_show")?, s)?, target))
                    }
                }));
            }
        }
        let over = Number(u.number(if u.truth(u.get(this, "_overWanted")?) {
            Number(1.0)
        } else {
            Number(0.0)
        }));
        u.set(
            this,
            "_over",
            u.send(
                u.class("survarium.player.PerkSlotMark")?,
                "toward",
                &[u.get(this, "_over")?, over, step],
            )?,
        )?;
        settled = Flag(u.truth({
            let test = settled;
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(this, "_over")?, over))
            }
        }));
        u.send(this, "apply", &[])?;
        if u.truth(settled) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onFrame")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn toward(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let target = Number(u.number(Value::arg(args, 1)));
        let step = Number(u.number(Value::arg(args, 2)));
        Ok(Number(u.number(
            if u.compare(value, target, Comparison::Less) {
                u.send(u.class("Math")?, "min", &[target, u.plus(value, step)])?
            } else {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[target, Number((u.number(value)) - (u.number(step)))],
                )?
            },
        )))
    }

    fn ease(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let t = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            ((u.number(t)) * (u.number(t))) * ((3.0) - ((2.0) * (u.number(t)))),
        ))
    }

    fn apply(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut s: Value;
        {
            let iteration_values = u.list(&[
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                s = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                u.set(
                    u.at(u.get(this, "_rest")?, s)?,
                    "alpha",
                    u.send(
                        u.class("survarium.player.PerkSlotMark")?,
                        "ease",
                        &[u.at(u.get(this, "_show")?, s)?],
                    )?,
                )?;
                u.set(
                    u.at(u.get(this, "_lift")?, s)?,
                    "alpha",
                    Number(
                        (u.number(u.send(
                            u.class("survarium.player.PerkSlotMark")?,
                            "ease",
                            &[u.at(u.get(this, "_show")?, s)?],
                        )?)) * (u.number(u.send(
                            u.class("survarium.player.PerkSlotMark")?,
                            "ease",
                            &[u.get(this, "_over")?],
                        )?)),
                    ),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn draw_looks(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut s: Value;
        let mut g: Value;
        let mut line: Value;
        let mut p: Value;
        let w = Number(u.number(u.get(this, "_w")?));
        let h = Number(u.number(u.get(this, "_h")?));
        let edge = u.list(&[
            u.list(&[Number(0.0), Number(0.0), w, Number(1.0)]),
            u.list(&[Number(0.0), Number((u.number(h)) - (1.0)), w, Number(1.0)]),
            u.list(&[
                Number(0.0),
                Number(1.0),
                Number(1.0),
                Number((u.number(h)) - (2.0)),
            ]),
            u.list(&[
                Number((u.number(w)) - (1.0)),
                Number(1.0),
                Number(1.0),
                Number((u.number(h)) - (2.0)),
            ]),
        ]);
        let depth = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.send(u.class("Math")?, "min", &[w, h])?)) / (9.0),
            )],
        )?));
        let rise = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(h)) / (2.0))],
        )?));
        {
            let iteration_values = u.list(&[
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                s = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                {
                    let iteration_values = u.list(&[
                        u.get(u.at(u.get(this, "_rest")?, s)?, "graphics")?,
                        u.get(u.at(u.get(this, "_lift")?, s)?, "graphics")?,
                    ]);
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        g = u.at(iteration_values, key_of)?;
                        u.send(g, "clear", &[])?;
                        line = Number(u.number(
                            if u.equals(g, u.get(u.at(u.get(this, "_rest")?, s)?, "graphics")?) {
                                Number(0.5)
                            } else {
                                Number(1.0)
                            },
                        ));
                        {
                            let iteration_values = edge;
                            for key_of in u.keys(iteration_values)? {
                                u.iteration()?;
                                p = u.at(iteration_values, key_of)?;
                                u.send(g, "beginFill", &[Number(16765503.0), line])?;
                                u.send(
                                    g,
                                    "drawRect",
                                    &[
                                        u.at(p, Number(0.0))?,
                                        u.at(p, Number(1.0))?,
                                        u.at(p, Number(2.0))?,
                                        u.at(p, Number(3.0))?,
                                    ],
                                )?;
                                u.send(g, "endFill", &[])?;
                            }
                        }
                        if u.truth(u.send(this, "allRound", &[s])?) {
                            u.send(
                                u.class("survarium.player.PerkSlotMark")?,
                                "glow",
                                &[
                                    g,
                                    Number(1.0),
                                    Number(1.0),
                                    Number((u.number(w)) - (2.0)),
                                    depth,
                                    Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
                                ],
                            )?;
                            u.send(
                                u.class("survarium.player.PerkSlotMark")?,
                                "glow",
                                &[
                                    g,
                                    Number(1.0),
                                    Number(((u.number(h)) - (1.0)) - (u.number(depth))),
                                    Number((u.number(w)) - (2.0)),
                                    depth,
                                    Number((-(u.number(u.get(u.class("Math")?, "PI")?))) / (2.0)),
                                ],
                            )?;
                            u.send(
                                u.class("survarium.player.PerkSlotMark")?,
                                "glow",
                                &[
                                    g,
                                    Number(1.0),
                                    Number(1.0),
                                    depth,
                                    Number((u.number(h)) - (2.0)),
                                    Number(0.0),
                                ],
                            )?;
                            u.send(
                                u.class("survarium.player.PerkSlotMark")?,
                                "glow",
                                &[
                                    g,
                                    Number(((u.number(w)) - (1.0)) - (u.number(depth))),
                                    Number(1.0),
                                    depth,
                                    Number((u.number(h)) - (2.0)),
                                    u.get(u.class("Math")?, "PI")?,
                                ],
                            )?;
                        } else {
                            u.send(
                                u.class("survarium.player.PerkSlotMark")?,
                                "glow",
                                &[
                                    g,
                                    Number(1.0),
                                    Number(((u.number(h)) - (1.0)) - (u.number(rise))),
                                    Number((u.number(w)) - (2.0)),
                                    rise,
                                    Number((-(u.number(u.get(u.class("Math")?, "PI")?))) / (2.0)),
                                ],
                            )?;
                        }
                    }
                }
            }
        }
        u.send(u.path(this, &["_tip", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.path(this, &["_tip", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn glow(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let h = Number(u.number(Value::arg(args, 4)));
        let angle = Number(u.number(Value::arg(args, 5)));

        let m = u.construct(u.class("Matrix")?, &[])?;
        u.send(m, "createGradientBox", &[w, h, angle, x, y])?;
        u.send(
            g,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "LINEAR")?,
                u.list(&[Number(16765503.0), Number(16765503.0)]),
                u.list(&[Number(0.16), Number(0.0)]),
                u.list(&[Number(0.0), Number(255.0)]),
                m,
            ],
        )?;
        u.send(g, "drawRect", &[x, y, w, h])?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WEAPON", Number(1.0))?;
        u.set(this, "TAKEN", Number(1.0))?;
        u.set(this, "DECLINED", Number(2.0))?;
        u.set(this, "DISPLACED", u.text("perkSlotDisplaced"))?;
        u.set(this, "FADE_MS", Number(130.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let perk = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut state: Value;
        u.set(
            this,
            "_shown",
            u.get(u.class("survarium.player.PerkSlotMark")?, "NONE")?,
        )?;
        u.set(this, "_w", Number(0.0))?;
        u.set(this, "_h", Number(0.0))?;
        u.set(
            this,
            "_rest",
            u.list(&[
                Null,
                u.construct(u.class("Shape")?, &[])?,
                u.construct(u.class("Shape")?, &[])?,
            ]),
        )?;
        u.set(
            this,
            "_lift",
            u.list(&[
                Null,
                u.construct(u.class("Shape")?, &[])?,
                u.construct(u.class("Shape")?, &[])?,
            ]),
        )?;
        u.set(
            this,
            "_show",
            u.list(&[Number(0.0), Number(0.0), Number(0.0)]),
        )?;
        u.set(this, "_over", Number(0.0))?;
        u.set(this, "_frameAt", Number(-1.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_perk", perk)?;
        u.set(this, "visible", Flag(false))?;
        {
            let iteration_values = u.list(&[
                u.get(u.class("survarium.player.PerkSlotMark")?, "TAKEN")?,
                u.get(u.class("survarium.player.PerkSlotMark")?, "DECLINED")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                state = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                u.send(this, "addChild", &[u.at(u.get(this, "_rest")?, state)?])?;
                u.send(this, "addChild", &[u.at(u.get(this, "_lift")?, state)?])?;
                u.set(
                    u.at(u.get(this, "_rest")?, state)?,
                    "alpha",
                    u.set(u.at(u.get(this, "_lift")?, state)?, "alpha", Number(0.0))?,
                )?;
            }
        }
        u.set(
            this,
            "_tip",
            u.construct(u.class("survarium.player.ReasonsTip")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_tip")?])?;
        u.send(u.get(this, "_tip")?, "validateNow", &[])?;
        u.set(
            u.get(this, "_tip")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onClick")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onOver")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onOut")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod perk_switch {
    use super::*;
    pub const PERK_SWITCH: Panel = Panel {
        name: "survarium.player.PerkSwitch",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ASK", Kind::Int),
            Field("FILL", Kind::Int),
            Field("LIST", Kind::Int),
            Field("TIMEOUT", Kind::Int),
            Field("WAIT_MS", Kind::Int),
        ],
        instance: &[
            Field("send", Kind::Reference),
            Field("_asked", Kind::Reference),
            Read("asked", get_asked),
            Method("step", step),
            Method("end", end),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_asked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_asked")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    Number(
                        (u.number(u.builtin(Builtin::Time, &[])?))
                            - (u.number(u.path(this, &["_asked", "at"])?)),
                    ),
                    u.get(u.class("survarium.player.PerkSwitch")?, "WAIT_MS")?,
                    Comparison::Less,
                ))
            }
        })))
    }

    fn step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Value::arg(args, 1);

        let out = u.record(&[
            ("accepted", Flag(false)),
            ("fills", u.list(&[])),
            ("tell", Flag(false)),
        ]);
        if (!u.get(this, "_asked")?.missing()) && (!(u.truth(u.get(this, "asked")?))) {
            u.send(this, "end", &[out])?;
        }
        'choice1: {
            let case_value = event;
            let choice = if case_value == u.get(u.class("survarium.player.PerkSwitch")?, "ASK")? {
                0
            } else if case_value == u.get(u.class("survarium.player.PerkSwitch")?, "FILL")? {
                1
            } else if case_value == u.get(u.class("survarium.player.PerkSwitch")?, "LIST")? {
                2
            } else if case_value == u.get(u.class("survarium.player.PerkSwitch")?, "TIMEOUT")? {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.get(this, "_asked")?.missing() {
                    u.set(
                        this,
                        "_asked",
                        u.record(&[
                            (
                                "request",
                                Number(f64::from(u.int(u.get(value, "request")?))),
                            ),
                            ("kit", Number(f64::from(u.int(u.get(value, "kit")?) as u32))),
                            ("at", u.builtin(Builtin::Time, &[])?),
                            ("fill", Null),
                        ]),
                    )?;
                    u.set(out, "accepted", Flag(true))?;
                    u.send(
                        this,
                        "send",
                        &[Number(f64::from(u.int(u.get(value, "request")?)))],
                    )?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if (!u.get(this, "_asked")?.missing())
                    && (u.equals(
                        Number(f64::from(u.int(u.get(value, "profileId")?) as u32)),
                        u.path(this, &["_asked", "kit"])?,
                    ))
                {
                    u.set(u.get(this, "_asked")?, "fill", value)?;
                } else {
                    u.set(this, "_asked", Null)?;
                    u.send(u.get(out, "fills")?, "push", &[value])?;
                    u.set(out, "tell", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if u.get(this, "_asked")?.missing() {
                    u.set(out, "tell", Flag(true))?;
                } else if u.equals(
                    Number(f64::from(u.int(value))),
                    u.path(this, &["_asked", "request"])?,
                ) {
                    u.send(this, "end", &[out])?;
                }
                break 'choice1;
            }
            if choice <= 3 && !u.get(this, "_asked")?.missing() {
                u.send(this, "end", &[out])?;
            }
        }
        Ok(out)
    }

    fn end(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let out = Value::arg(args, 0);
        if !u.path(this, &["_asked", "fill"])?.missing() {
            u.send(
                u.get(out, "fills")?,
                "push",
                &[u.path(this, &["_asked", "fill"])?],
            )?;
        }
        u.set(this, "_asked", Null)?;
        u.set(out, "tell", Flag(true))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FILL", Number(1.0))?;
        u.set(this, "LIST", Number(2.0))?;
        u.set(this, "TIMEOUT", Number(3.0))?;
        u.set(this, "WAIT_MS", Number(3000.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let send = Value::arg(args, 0);
        u.base_init(this, "Object", &[])?;
        u.set(this, "send", send)?;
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
            Field("_tabs", Kind::Reference),
            Method("getSelectedProfileData", get_selected_profile_data),
            Method("getProfileData", get_profile_data),
            Method("selectProfile", select_profile),
            Method("updateTabGlow", update_tab_glow),
            Method("setupProfiles", setup_profiles),
            Method("acceptCreateProfie", accept_create_profie),
            Method("onProfileSelected", on_profile_selected),
        ],
        start: None,
        create: Some(build),
    };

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

        let mut profile_name: Value;
        u.set(this, "_profiles", p)?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_profiles", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(u.get(this, "_profiles")?, i)?, "index", i)?;
            profile_name = u.coerce(
                u.add(&[
                    u.text("«"),
                    u.send(
                        u.class("survarium.Util")?,
                        "escapeHtml",
                        &[u.get(u.at(u.get(this, "_profiles")?, i)?, "name")?],
                    )?,
                    u.text("»"),
                ]),
                Kind::String,
            );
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
            u.set(u.at(u.get(this, "_profiles")?, i)?, "label", profile_name)?;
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
                                            &[u.get(u.at(u.get(this, "_profiles")?, i)?, "level")?],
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
            u.set(
                u.at(u.get(this, "_profiles")?, i)?,
                "editable",
                u.get(this, "local")?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if ((!u.get(this, "_tabs")?.missing())
            && (u.truth(u.send(
                u.class("survarium.data.Guesses")?,
                "same",
                &[u.get(this, "_profiles")?, u.get(this, "_tabs")?],
            )?)))
            && (u.truth(u.send(
                u.class("survarium.data.Guesses")?,
                "same",
                &[u.get(this, "_tabs")?, u.get(this, "_profiles")?],
            )?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_tabs", u.get(this, "_profiles")?)?;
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

pub mod reasons_tip {
    use super::*;
    pub const REASONS_TIP: Panel = Panel {
        name: "survarium.player.ReasonsTip",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[
            Field("ROW_PAD", Kind::Int),
            Field("COLUMN_GAP", Kind::Int),
            Field("ROW_GAP", Kind::Int),
            Field("LIST_COLOUR", Kind::Uint),
            Field("ANCHOR_GAP", Kind::Int),
            Field("WRAP_LEAST", Kind::Int),
            Method("over", over),
            Method("beside", beside),
        ],
        instance: &[
            Field("anchor", Kind::Reference),
            Field("toRight", Kind::Boolean),
            Method("showNow", show_now),
            Method("hideNow", hide_now),
            Method("showTip", show_tip),
            Method("fit", fit),
            Method("fitRows", fit_rows),
            Method("cell", cell),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn over(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let parent = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let h = Number(u.number(Value::arg(args, 4)));
        let text = u.coerce(Value::arg(args, 5), Kind::String);

        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "x", x)?;
        u.set(holder, "y", y)?;
        let tip = u.construct(u.class("survarium.player.ReasonsTip")?, &[])?;
        u.send(
            u.get(tip, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(tip, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.get(tip, "graphics")?, "endFill", &[])?;
        u.send(holder, "addChild", &[tip])?;
        u.send(parent, "addChild", &[holder])?;
        u.send(tip, "validateNow", &[])?;
        u.set(
            tip,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        u.set(tip, "tipData", u.record(&[("name", text)]))?;
        Ok(holder)
    }

    fn beside(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let w = Number(u.number(Value::arg(args, 1)));
        let h = Number(u.number(Value::arg(args, 2)));
        let text = u.coerce(Value::arg(args, 3), Kind::String);

        let holder = u.send(
            this,
            "over",
            &[control, Number(0.0), Number(0.0), w, h, text],
        )?;
        let tip = u.cast(
            u.send(holder, "getChildAt", &[Number(0.0)])?,
            u.class("survarium.player.ReasonsTip")?,
        );
        u.set(tip, "anchor", tip)?;
        u.set(tip, "toRight", Flag(true))?;
        Ok(holder)
    }

    fn show_now(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "stage")?.missing() {
            u.send(this, "showTip", &[])?;
        }
        Ok(Undefined)
    }

    fn hide_now(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "handleDeleted", &[Null])?;
        Ok(Undefined)
    }

    fn show_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        let mut at = Null;
        u.base_send(this, "scaleform.clik.controls.ToolTip", "showTip", &[e])?;
        match (|| -> Reply<Option<Value>> {
            if (!u.get(this, "tipData")?.missing())
                && (u.is(u.path(this, &["tipData", "rows"])?, u.class("Array")?))
            {
                u.send(
                    this,
                    "fitRows",
                    &[
                        u.get(this, "_tip_content")?,
                        u.cast(u.path(this, &["tipData", "rows"])?, u.class("Array")?),
                    ],
                )?;
            } else {
                u.send(this, "fit", &[u.get(this, "_tip_content")?])?;
            }
            if ((!u.get(this, "anchor")?.missing()) && (!u.get(this, "_tip_content")?.missing()))
                && (!u.path(this, &["_tip_content", "parent"])?.missing())
            {
                at = u.send(
                    u.get(this, "anchor")?,
                    "getBounds",
                    &[u.path(this, &["_tip_content", "parent"])?],
                )?;
                u.set(
                    u.get(this, "_tip_content")?,
                    "x",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[if u.truth(u.get(this, "toRight")?) {
                            u.plus(
                                u.get(at, "right")?,
                                u.get(u.class("survarium.player.ReasonsTip")?, "ANCHOR_GAP")?,
                            )
                        } else {
                            u.get(at, "left")?
                        }],
                    )?,
                )?;
                u.set(
                    u.get(this, "_tip_content")?,
                    "y",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(4.0),
                            u.send(
                                u.class("Math")?,
                                "round",
                                &[if u.truth(u.get(this, "toRight")?) {
                                    Number(
                                        ((u.number(
                                            u.plus(u.get(at, "top")?, u.get(at, "bottom")?),
                                        )) - (u
                                            .number(u.path(this, &["_tip_content", "height"])?)))
                                            / (2.0),
                                    )
                                } else {
                                    Number(
                                        ((u.number(u.get(at, "top")?))
                                            - (u.number(
                                                u.path(this, &["_tip_content", "height"])?,
                                            )))
                                            - (u.number(u.get(
                                                u.class("survarium.player.ReasonsTip")?,
                                                "ANCHOR_GAP",
                                            )?)),
                                    )
                                }],
                            )?,
                        ],
                    )?,
                )?;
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

    fn fit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);

        let mut span: Value;
        let mut format: Value;

        if ((renderer.missing()) || (u.get(renderer, "textField")?.missing()))
            || (u.get(renderer, "constraints")?.missing())
        {
            return Ok(Undefined);
        }
        let field = u.cast(u.get(renderer, "textField")?, u.class("TextField")?);
        let element = u.send(
            u.get(renderer, "constraints")?,
            "getElement",
            &[u.text("textField")],
        )?;
        if (field.missing()) || (element.missing()) {
            return Ok(Undefined);
        }
        u.set(
            element,
            "left",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.get(element, "left")?,
                    u.plus(u.get(element, "right")?, Number(1.0)),
                ],
            )?,
        )?;
        u.set(field, "multiline", Flag(true))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "text",
            u.string(if !u.get(this, "tipData")?.missing() {
                u.path(this, &["tipData", "name"])?
            } else {
                u.text("")
            }),
        )?;
        {
            let iteration_values = if (!u.get(this, "tipData")?.missing())
                && (u.is(u.path(this, &["tipData", "colours"])?, u.class("Array")?))
            {
                u.path(this, &["tipData", "colours"])?
            } else {
                u.list(&[])
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                span = u.at(iteration_values, key_of)?;
                format = u.send(
                    field,
                    "getTextFormat",
                    &[u.at(span, Number(0.0))?, u.at(span, Number(1.0))?],
                )?;
                u.set(format, "color", u.at(span, Number(2.0))?)?;
                u.send(
                    field,
                    "setTextFormat",
                    &[format, u.at(span, Number(0.0))?, u.at(span, Number(1.0))?],
                )?;
            }
        }
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                u.get(field, "textWidth")?,
                u.get(element, "left")?,
                u.get(element, "right")?,
                Number(5.0),
            ])],
        )?));
        let h = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                u.get(field, "textHeight")?,
                u.get(element, "top")?,
                u.get(element, "bottom")?,
                Number(5.0),
            ])],
        )?));
        u.set(renderer, "width", w)?;
        u.set(renderer, "height", h)?;
        u.send(u.get(renderer, "constraints")?, "update", &[w, h])?;
        Ok(Undefined)
    }

    fn fit_rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        let rows = Value::arg(args, 1);

        let mut row: Value;
        let mut r: Value;
        let mut held: Value;
        let mut wrapped: Value;

        if ((renderer.missing()) || (u.get(renderer, "textField")?.missing()))
            || (u.get(renderer, "constraints")?.missing())
        {
            return Ok(Undefined);
        }
        let field = u.cast(u.get(renderer, "textField")?, u.class("TextField")?);
        u.set(field, "text", u.text("M"))?;
        let format = u.send(field, "getTextFormat", &[Number(0.0), Number(1.0)])?;
        u.set(field, "text", u.text(""))?;
        u.set(field, "visible", Flag(false))?;
        let cells = u.construct(u.class("Sprite")?, &[])?;
        let left = u.list(&[]);
        let right = u.list(&[]);
        let mut left_width = Number(0.0);
        let mut right_width = Number(0.0);
        let mut wraps = Flag(false);
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(
                    left,
                    "push",
                    &[u.send(
                        this,
                        "cell",
                        &[field, format, u.string(u.at(row, Number(0.0))?)],
                    )?],
                )?;
                u.send(
                    right,
                    "push",
                    &[u.send(
                        this,
                        "cell",
                        &[field, format, u.string(u.at(row, Number(1.0))?)],
                    )?],
                )?;
                left_width = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        left_width,
                        u.get(
                            u.at(left, Number((u.number(u.get(left, "length")?)) - (1.0)))?,
                            "textWidth",
                        )?,
                    ],
                )?));
                if u.at(row, Number(2.0))? == Flag(true) {
                    wraps = Flag(true);
                } else {
                    right_width = Number(u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            right_width,
                            u.get(
                                u.at(right, Number((u.number(u.get(right, "length")?)) - (1.0)))?,
                                "textWidth",
                            )?,
                        ],
                    )?));
                }
            }
        }
        if u.truth(wraps) {
            right_width = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    right_width,
                    u.get(u.class("survarium.player.ReasonsTip")?, "WRAP_LEAST")?,
                ],
            )?));
            r = Number(0.0);
            while u.compare(r, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.at(u.at(rows, r)?, Number(2.0))? == Flag(true) {
                    u.set(u.at(right, r)?, "wordWrap", Flag(true))?;
                    u.set(u.at(right, r)?, "multiline", Flag(true))?;
                    u.set(u.at(right, r)?, "width", u.plus(right_width, Number(4.0)))?;
                    u.set(
                        u.at(right, r)?,
                        "text",
                        u.string(u.at(u.at(rows, r)?, Number(1.0))?),
                    )?;
                    u.set(
                        u.at(right, r)?,
                        "textColor",
                        u.get(u.class("survarium.player.ReasonsTip")?, "LIST_COLOUR")?,
                    )?;
                }
                r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
            }
            held = Number(0.0);
            {
                let iteration_values = right;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    wrapped = u.at(iteration_values, key_of)?;
                    held = Number(u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[held, u.get(wrapped, "textWidth")?],
                    )?));
                }
            }
            right_width = Number(u.number(held));
            r = Number(0.0);
            while u.compare(r, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.at(u.at(rows, r)?, Number(2.0))? == Flag(true) {
                    u.set(u.at(right, r)?, "width", u.plus(right_width, Number(4.5)))?;
                }
                r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
            }
        }
        let group_gap = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.get(u.at(left, Number(0.0))?, "textHeight")?)) / (2.0),
            )],
        )?));
        let mut y = Number(u.number(u.get(u.class("survarium.player.ReasonsTip")?, "ROW_PAD")?));
        let mut i = Number(0.0);
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(left, i)?,
                "x",
                Number(
                    (u.number(u.get(u.class("survarium.player.ReasonsTip")?, "ROW_PAD")?)) - (2.0),
                ),
            )?;
            u.set(u.at(left, i)?, "y", Number((u.number(y)) - (2.0)))?;
            u.set(
                u.at(right, i)?,
                "x",
                Number(
                    (u.number(u.add(&[
                        u.get(u.class("survarium.player.ReasonsTip")?, "ROW_PAD")?,
                        left_width,
                        u.get(u.class("survarium.player.ReasonsTip")?, "COLUMN_GAP")?,
                    ]))) - (2.0),
                ),
            )?;
            u.set(u.at(right, i)?, "y", Number((u.number(y)) - (2.0)))?;
            u.send(cells, "addChild", &[u.at(left, i)?])?;
            u.send(cells, "addChild", &[u.at(right, i)?])?;
            y = Number(u.number(u.plus(
                y,
                u.plus(
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            u.get(u.at(left, i)?, "textHeight")?,
                            u.get(u.at(right, i)?, "textHeight")?,
                        ],
                    )?,
                    if u.compare(
                        u.plus(i, Number(1.0)),
                        u.get(rows, "length")?,
                        Comparison::Less,
                    ) {
                        if u.at(u.at(rows, u.plus(i, Number(1.0)))?, Number(2.0))? == Flag(true) {
                            u.get(u.class("survarium.player.ReasonsTip")?, "ROW_GAP")?
                        } else {
                            group_gap
                        }
                    } else {
                        Number(0.0)
                    },
                ),
            )));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                Number(
                    (u.number(u.get(u.class("survarium.player.ReasonsTip")?, "ROW_PAD")?)) * (2.0),
                ),
                left_width,
                u.get(u.class("survarium.player.ReasonsTip")?, "COLUMN_GAP")?,
                right_width,
            ])],
        )?));
        let h = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.plus(
                y,
                u.get(u.class("survarium.player.ReasonsTip")?, "ROW_PAD")?,
            )],
        )?));
        u.set(renderer, "width", w)?;
        u.set(renderer, "height", h)?;
        u.send(u.get(renderer, "constraints")?, "update", &[w, h])?;
        u.set(cells, "scaleX", u.get(field, "scaleX")?)?;
        u.set(cells, "scaleY", u.get(field, "scaleY")?)?;
        u.send(renderer, "addChild", &[cells])?;
        let place = u.cast(
            if !u.get(renderer, "parent")?.missing() {
                u.get(renderer, "parent")?
            } else {
                renderer
            },
            u.class("DisplayObject")?,
        );
        let art = u.send(renderer, "getBounds", &[place])?;
        let text = u.send(cells, "getBounds", &[place])?;
        u.send(text, "inflate", &[Number(-2.0), Number(-2.0)])?;
        let from = u.send(
            renderer,
            "globalToLocal",
            &[u.send(
                place,
                "localToGlobal",
                &[u.construct(u.class("Point")?, &[Number(0.0), Number(0.0)])?],
            )?],
        )?;
        let to = u.send(
            renderer,
            "globalToLocal",
            &[u.send(
                place,
                "localToGlobal",
                &[u.construct(
                    u.class("Point")?,
                    &[
                        Number(
                            (((u.number(u.plus(u.get(art, "left")?, u.get(art, "right")?)))
                                - (u.number(u.get(text, "left")?)))
                                - (u.number(u.get(text, "right")?)))
                                / (2.0),
                        ),
                        Number(
                            (((u.number(u.plus(u.get(art, "top")?, u.get(art, "bottom")?)))
                                - (u.number(u.get(text, "top")?)))
                                - (u.number(u.get(text, "bottom")?)))
                                / (2.0),
                        ),
                    ],
                )?],
            )?],
        )?;
        {
            let target_obj = cells;
            u.set(
                target_obj,
                "x",
                u.plus(
                    u.get(target_obj, "x")?,
                    Number((u.number(u.get(to, "x")?)) - (u.number(u.get(from, "x")?))),
                ),
            )?
        };
        {
            let target_obj = cells;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number((u.number(u.get(to, "y")?)) - (u.number(u.get(from, "y")?))),
                ),
            )?
        };
        Ok(Undefined)
    }

    fn cell(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let format = Value::arg(args, 1);
        let text = u.coerce(Value::arg(args, 2), Kind::String);

        let cell = u.construct(u.class("TextField")?, &[])?;
        u.set(cell, "embedFonts", u.get(field, "embedFonts")?)?;
        u.set(cell, "antiAliasType", u.get(field, "antiAliasType")?)?;
        u.set(cell, "defaultTextFormat", format)?;
        u.set(cell, "selectable", Flag(false))?;
        u.set(cell, "mouseEnabled", Flag(false))?;
        u.set(cell, "multiline", Flag(false))?;
        u.set(cell, "wordWrap", Flag(false))?;
        u.set(
            cell,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(cell, "text", text)?;
        Ok(cell)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ROW_PAD", Number(8.0))?;
        u.set(this, "COLUMN_GAP", Number(16.0))?;
        u.set(this, "ROW_GAP", Number(1.0))?;
        u.set(this, "LIST_COLOUR", Number(6908265.0))?;
        u.set(this, "ANCHOR_GAP", Number(4.0))?;
        u.set(this, "WRAP_LEAST", Number(400.0))?;
        Ok(Undefined)
    }
}

pub mod regeneration_explanation {
    use super::*;
    pub const REGENERATION_EXPLANATION: Panel = Panel {
        name: "survarium.player.RegenerationExplanation",
        base: "Object",
        interfaces: &["survarium.player.IKitStat"],
        shared: &[
            Field("HEALTH_ICON", Kind::Uint),
            Field("STAMINA_ICON", Kind::Uint),
            Field("DELAY_ICON", Kind::Uint),
            Field("STAMINA_SKILL", Kind::Uint),
            Field("METABOLISM_SKILL", Kind::Uint),
            Field("LIMIT_SKILL", Kind::Uint),
            Method("of", of),
            Method("seconds", seconds),
            Method("signedSeconds", signed_seconds),
        ],
        instance: &[
            Field("_body", Kind::Reference),
            Field("_health", Kind::Reference),
            Field("_stamina", Kind::Reference),
            Field("_delay", Kind::Reference),
            Field("_limit", Kind::Reference),
            Read("body", get_body),
            Read("stamina", get_stamina),
            Read("label", get_label),
            Read("value", get_value),
            Read("valueStyle", get_value_style),
            Read("title", get_title),
            Read("titleValue", get_title_value),
            Read("titleStyle", get_title_style),
            Method("rows", rows),
            Read("delayText", get_delay_text),
            Read("healText", get_heal_text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);
        let items = Value::arg(args, 1);

        let mut item: Value;

        let health = u.construct(
            u.class("survarium.player.RegenerationParts")?,
            &[
                Number(
                    (u.number(u.send(kit, "at", &[Number(2.0)])?))
                        - (u.number(u.send(
                            u.class("survarium.player.KitItems")?,
                            "fromBlock",
                            &[u.get(items, "regeneration")?],
                        )?)),
                ),
                Number(0.0),
                u.send(u.get(items, "regeneration")?, "concat", &[])?,
            ],
        )?;
        let delay_skills = Number(
            (u.number(u.send(kit, "at", &[Number(10.0)])?))
                - (u.number(u.send(
                    u.class("survarium.player.KitItems")?,
                    "fromBlock",
                    &[u.get(items, "regenerationDelay")?],
                )?)),
        );
        let limit_skills = Number(
            (u.number(u.send(kit, "at", &[Number(9.0)])?))
                - (u.number(u.send(
                    u.class("survarium.player.KitItems")?,
                    "fromBlock",
                    &[u.get(items, "regenerationLimit")?],
                )?)),
        );
        let mut sooner = Number(u.number(delay_skills));
        let mut raise = Number(u.number(limit_skills));
        let delay = u.send(u.get(items, "regenerationDelay")?, "concat", &[])?;
        let limit = u.send(u.get(items, "regenerationLimit")?, "concat", &[])?;
        {
            let iteration_values = delay;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                sooner = Number(u.number(u.plus(sooner, u.get(item, "value")?)));
            }
        }
        {
            let iteration_values = limit;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                raise = Number(u.number(u.plus(raise, u.get(item, "value")?)));
            }
        }
        if u.compare(
            u.get(kit, "metabolismRank")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.send(
                delay,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[u.get(this, "METABOLISM_SKILL")?],
                        )?,
                    ),
                    (
                        "value",
                        Number(
                            -(u.number(u.send(
                                u.class("survarium.player.BodyRegeneration")?,
                                "metabolismSeconds",
                                &[u.get(kit, "metabolismRank")?],
                            )?)),
                        ),
                    ),
                ])],
            )?;
        }
        if !u.equals(delay_skills, Number(0.0)) {
            u.send(
                delay,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_skills")],
                        )?,
                    ),
                    ("value", delay_skills),
                ])],
            )?;
        }
        if !u.equals(limit_skills, Number(0.0)) {
            u.send(
                limit,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[u.get(this, "LIMIT_SKILL")?],
                        )?,
                    ),
                    ("value", limit_skills),
                ])],
            )?;
        }
        let body = u.send(
            u.class("survarium.player.BodyRegeneration")?,
            "of",
            &[
                u.get(kit, "metabolismRank")?,
                u.get(health, "total")?,
                sooner,
                raise,
            ],
        )?;
        if body.missing() {
            return Ok(Null);
        }
        u.construct(
            u.class("survarium.player.RegenerationExplanation")?,
            &[
                body,
                health,
                u.construct(
                    u.class("survarium.player.RegenerationParts")?,
                    &[
                        Number(
                            (u.number(u.send(kit, "at", &[Number(3.0)])?))
                                - (u.number(u.send(
                                    u.class("survarium.player.KitItems")?,
                                    "fromBlock",
                                    &[u.get(items, "staminaRegeneration")?],
                                )?)),
                        ),
                        u.get(this, "STAMINA_SKILL")?,
                        u.send(u.get(items, "staminaRegeneration")?, "concat", &[])?,
                    ],
                )?,
                delay,
                limit,
            ],
        )
    }

    fn get_body(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_body")
    }

    fn get_stamina(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["_stamina", "total"])?)))
    }

    fn get_label(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_regeneration_label")],
            )?,
            Kind::String,
        ))
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.get(this, "delayText")?,
                u.text(" / "),
                u.get(this, "healText")?,
            ]),
            Kind::String,
        ))
    }

    fn get_value_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.compare(
                u.path(this, &["_body", "comparison"])?,
                Number(0.0),
                Comparison::Less,
            ) {
                u.text("weight_warning")
            } else {
                if u.compare(
                    u.path(this, &["_body", "comparison"])?,
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    u.text("green")
                } else {
                    u.text("highlight")
                }
            },
            Kind::String,
        ))
    }

    fn get_title(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_regeneration_delay")],
                )?,
                u.text(": "),
                u.get(this, "delayText")?,
            ]),
            Kind::String,
        ))
    }

    fn get_title_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "delayText")?, Kind::String))
    }

    fn get_title_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.compare(
                u.path(this, &["_body", "delay"])?,
                u.path(this, &["_body", "baseDelay"])?,
                Comparison::Less,
            ) {
                u.text("green")
            } else {
                if u.compare(
                    u.path(this, &["_body", "delay"])?,
                    u.path(this, &["_body", "baseDelay"])?,
                    Comparison::Greater,
                ) {
                    u.text("red")
                } else {
                    u.text("white")
                }
            },
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let heal = u.coerce(u.get(this, "healText")?, Kind::String);
        let healing = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_regeneration_to"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_unit_percent"),
                            u.send(
                                u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number(
                                        (u.number(u.path(this, &["_body", "limit"])?)) * (100.0),
                                    )],
                                )?,
                                "toString",
                                &[],
                            )?,
                        ],
                    )?,
                ],
            )?,
            Kind::String,
        );
        let stamina = u.coerce(u.path(this, &["_stamina", "percentText"])?, Kind::String);
        let mut result = u.send(
            u.class("survarium.player.SourceRows")?,
            "rows",
            &[
                u.get(this, "_delay")?,
                u.get(
                    u.class("survarium.player.RegenerationExplanation")?,
                    "DELAY_ICON",
                )?,
                u.get(
                    u.class("survarium.player.RegenerationExplanation")?,
                    "signedSeconds",
                )?,
                Flag(true),
            ],
        )?;
        u.send(
            result,
            "push",
            &[u.record(&[
                ("heading", u.add(&[healing, u.text(": "), heal])),
                ("headingValue", heal),
                ("headingStyle", u.path(this, &["_health", "style"])?),
            ])],
        )?;
        result = u.send(
            result,
            "concat",
            &[u.send(
                u.get(this, "_health")?,
                "rows",
                &[u.get(
                    u.class("survarium.player.RegenerationExplanation")?,
                    "HEALTH_ICON",
                )?],
            )?],
        )?;
        result = u.send(
            result,
            "concat",
            &[u.send(
                u.class("survarium.player.SourceRows")?,
                "rows",
                &[
                    u.get(this, "_limit")?,
                    u.get(
                        u.class("survarium.player.RegenerationExplanation")?,
                        "HEALTH_ICON",
                    )?,
                    u.get(u.class("survarium.Util")?, "signedPercent")?,
                ],
            )?],
        )?;
        u.send(
            result,
            "push",
            &[u.record(&[
                (
                    "heading",
                    u.add(&[
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_regeneration_stamina")],
                        )?,
                        u.text(": "),
                        stamina,
                    ]),
                ),
                ("headingValue", stamina),
                ("headingStyle", u.path(this, &["_stamina", "style"])?),
            ])],
        )?;
        u.send(
            result,
            "concat",
            &[u.send(
                u.get(this, "_stamina")?,
                "rows",
                &[u.get(
                    u.class("survarium.player.RegenerationExplanation")?,
                    "STAMINA_ICON",
                )?],
            )?],
        )
    }

    fn get_delay_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.player.RegenerationExplanation")?,
                "seconds",
                &[u.path(this, &["_body", "delay"])?],
            )?,
            Kind::String,
        ))
    }

    fn get_heal_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.truth(u.builtin(Builtin::IsFinite, &[u.path(this, &["_body", "seconds"])?])?) {
                u.send(
                    u.class("survarium.player.RegenerationExplanation")?,
                    "seconds",
                    &[u.path(this, &["_body", "seconds"])?],
                )?
            } else {
                u.text("-")
            },
            Kind::String,
        ))
    }

    fn seconds(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_seconds"),
                    u.send(
                        u.class("survarium.Util")?,
                        "fixed",
                        &[value, Number(1.0), Flag(true)],
                    )?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn signed_seconds(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "signed",
                &[value, Number(2.0), u.text("st_srp_unit_seconds")],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HEALTH_ICON", Number(9.0))?;
        u.set(this, "STAMINA_ICON", Number(10.0))?;
        u.set(this, "DELAY_ICON", Number(31.0))?;
        u.set(this, "STAMINA_SKILL", Number(204.0))?;
        u.set(this, "METABOLISM_SKILL", Number(311.0))?;
        u.set(this, "LIMIT_SKILL", Number(334.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let body = Value::arg(args, 0);
        let health = Value::arg(args, 1);
        let stamina = Value::arg(args, 2);
        let delay = Value::arg(args, 3);
        let limit = Value::arg(args, 4);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_body", body)?;
        u.set(this, "_health", health)?;
        u.set(this, "_stamina", stamina)?;
        u.set(this, "_delay", delay)?;
        u.set(this, "_limit", limit)?;
        Ok(Undefined)
    }
}

pub mod regeneration_parts {
    use super::*;
    pub const REGENERATION_PARTS: Panel = Panel {
        name: "survarium.player.RegenerationParts",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_skills", Kind::Number),
            Field("_skill", Kind::Uint),
            Field("_items", Kind::Reference),
            Method("sources", sources),
            Read("total", get_total),
            Read("percent", get_percent),
            Read("percentText", get_percent_text),
            Read("style", get_style),
            Method("rows", rows),
        ],
        start: None,
        create: Some(build),
    };

    fn sources(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let result = u.send(u.get(this, "_items")?, "concat", &[])?;
        if !u.equals(u.get(this, "_skills")?, Number(0.0)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    (
                        "name",
                        if !u.equals(u.get(this, "_skill")?, Number(0.0)) {
                            u.send(
                                u.class("survarium.player.SpeedParts")?,
                                "skillName",
                                &[u.get(this, "_skill")?],
                            )?
                        } else {
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_skills")],
                            )?
                        },
                    ),
                    ("value", u.get(this, "_skills")?),
                ])],
            )?;
        }
        Ok(result)
    }

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut source: Value;
        let mut sum = Number(1.0);
        {
            let iteration_values = u.send(this, "sources", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                source = u.at(iteration_values, key_of)?;
                sum = Number(u.number(u.plus(sum, u.get(source, "value")?)));
            }
        }
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[Number(0.0), sum],
        )?)))
    }

    fn get_percent(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(u.get(this, "total")?)) * (100.0))],
        )?)))
    }

    fn get_percent_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_percent"),
                    u.send(u.get(this, "percent")?, "toString", &[])?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn get_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Greater) {
                u.text("green")
            } else {
                if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Less) {
                    u.text("red")
                } else {
                    u.text("white")
                }
            },
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.class("survarium.player.SourceRows")?,
            "rows",
            &[
                u.send(this, "sources", &[])?,
                icon,
                u.get(u.class("survarium.Util")?, "signedPercent")?,
            ],
        )
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skills = Number(u.number(Value::arg(args, 0)));
        let skill = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let items = Value::arg(args, 2);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_skills", skills)?;
        u.set(this, "_skill", skill)?;
        u.set(this, "_items", items)?;
        Ok(Undefined)
    }
}

pub mod slot_lock {
    use super::*;
    pub const SLOT_LOCK: Panel = Panel {
        name: "survarium.player.SlotLock",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_lock", Kind::Reference),
            Field("_mark", Kind::Reference),
            Field("_tip", Kind::Reference),
            Field("_area", Kind::Reference),
            Field("_pressed", Kind::Reference),
            Method("show", show),
            Method("hide", hide),
            Method("make", make),
            Method("onPress", on_press),
            Method("onRelease", on_release),
            Method("onClick", on_click),
        ],
        start: None,
        create: None,
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let doll = Value::arg(args, 0);
        let slot = Value::arg(args, 1);
        let text = u.coerce(Value::arg(args, 2), Kind::String);
        let pressed = Value::arg(args, 3);

        if u.get(this, "_lock")?.missing() {
            u.send(this, "make", &[doll])?;
        }
        u.set(this, "_pressed", pressed)?;
        let bounds = u.send(slot, "getBounds", &[doll])?;
        u.set(u.get(this, "_tip")?, "x", u.get(bounds, "x")?)?;
        u.set(u.get(this, "_tip")?, "y", u.get(bounds, "y")?)?;
        u.send(u.path(this, &["_area", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["_area", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_area", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(bounds, "width")?,
                u.get(bounds, "height")?,
            ],
        )?;
        u.send(u.path(this, &["_area", "graphics"])?, "endFill", &[])?;
        u.send(doll, "addChild", &[u.get(this, "_tip")?])?;
        u.send(u.get(this, "_area")?, "validateNow", &[])?;
        u.set(
            u.get(this, "_area")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        u.set(
            u.get(this, "_area")?,
            "tipData",
            u.record(&[("name", text)]),
        )?;
        u.set(
            u.get(this, "_area")?,
            "buttonMode",
            Flag(!pressed.missing()),
        )?;
        u.send(doll, "addChild", &[u.get(this, "_lock")?])?;
        let own = u.send(u.get(this, "_mark")?, "getBounds", &[u.get(this, "_lock")?])?;
        u.set(
            u.get(this, "_lock")?,
            "x",
            Number(
                (u.number(u.plus(
                    u.get(bounds, "x")?,
                    Number(
                        ((u.number(u.get(bounds, "width")?)) - (u.number(u.get(own, "width")?)))
                            / (2.0),
                    ),
                ))) - (u.number(u.get(own, "x")?)),
            ),
        )?;
        u.set(
            u.get(this, "_lock")?,
            "y",
            Number(
                (u.number(u.plus(
                    u.get(bounds, "y")?,
                    Number(
                        ((u.number(u.get(bounds, "height")?)) - (u.number(u.get(own, "height")?)))
                            / (2.0),
                    ),
                ))) - (u.number(u.get(own, "y")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.get(this, "_lock")?.missing()) && (!u.path(this, &["_lock", "parent"])?.missing()) {
            u.send(u.get(this, "_area")?, "hideNow", &[])?;
            u.send(
                u.path(this, &["_lock", "parent"])?,
                "removeChild",
                &[u.get(this, "_lock")?],
            )?;
            u.send(
                u.path(this, &["_tip", "parent"])?,
                "removeChild",
                &[u.get(this, "_tip")?],
            )?;
        }
        Ok(Undefined)
    }

    fn make(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let doll = Value::arg(args, 0);
        u.set(
            this,
            "_lock",
            u.construct(u.class("SkillLockSpriteRed")?, &[])?,
        )?;
        if u.equals(u.path(this, &["_lock", "numChildren"])?, Number(2.0)) {
            u.set(
                u.send(u.get(this, "_lock")?, "getChildAt", &[Number(0.0)])?,
                "visible",
                Flag(false),
            )?;
            u.set(
                this,
                "_mark",
                u.send(u.get(this, "_lock")?, "getChildAt", &[Number(1.0)])?,
            )?;
        } else {
            u.set(this, "_mark", u.get(this, "_lock")?)?;
        }
        u.set(u.get(this, "_lock")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "_lock")?, "mouseChildren", Flag(false))?;
        u.set(this, "_tip", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            this,
            "_area",
            u.construct(u.class("survarium.player.ReasonsTip")?, &[])?,
        )?;
        u.set(u.get(this, "_area")?, "focusable", Flag(false))?;
        u.send(u.get(this, "_tip")?, "addChild", &[u.get(this, "_area")?])?;
        u.send(
            u.get(this, "_area")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onClick")?,
            ],
        )?;
        if !u.get(doll, "stage")?.missing() {
            u.send(
                u.get(doll, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onPress")?,
                    Flag(true),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(doll, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "onRelease")?,
                    Flag(false),
                    Number(-1.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !u.equals(u.get(event, "target")?, u.get(this, "_area")?) {
            u.set(
                u.get(this, "_tip")?,
                "mouseEnabled",
                u.set(u.get(this, "_tip")?, "mouseChildren", Flag(false))?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_release(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_tip")?,
            "mouseEnabled",
            u.set(u.get(this, "_tip")?, "mouseChildren", Flag(true))?,
        )?;
        Ok(Undefined)
    }

    fn on_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (!u.get(this, "_pressed")?.missing())
            && (u.truth(u.send(
                u.class("survarium.player.PerkSlotMark")?,
                "rightClick",
                &[event],
            )?))
        {
            u.send(this, "_pressed", &[])?;
        }
        Ok(Undefined)
    }
}

pub mod source_rows {
    use super::*;
    pub const SOURCE_ROWS: Panel = Panel {
        name: "survarium.player.SourceRows",
        base: "Object",
        interfaces: &[],
        shared: &[Method("rows", rows)],
        instance: &[],
        start: None,
        create: None,
    };

    fn rows(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let sources = Value::arg(args, 0);
        let icon = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let text = Value::arg(args, 2);
        let lower_is_better = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));

        let mut source: Value;

        let mut row: Value;
        let mut entry: Value;
        let mut group: Value;
        let shown = u.list(&[]);
        {
            let iteration_values = sources;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                source = u.at(iteration_values, key_of)?;
                if !u.equals(
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number((u.number(u.get(source, "value")?)) * (1000.0))],
                    )?,
                    Number(0.0),
                ) {
                    u.send(shown, "push", &[source])?;
                }
            }
        }
        let result = u.list(&[]);
        {
            let iteration_values = shown;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                entry = u.record(&[
                    ("icon", icon),
                    ("label", u.get(row, "name")?),
                    (
                        "value",
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[
                                u.call(text, &[u.get(row, "value")?])?,
                                if !u.equals(
                                    Flag(u.compare(
                                        u.get(row, "value")?,
                                        Number(0.0),
                                        Comparison::Greater,
                                    )),
                                    lower_is_better,
                                ) {
                                    u.text("green")
                                } else {
                                    u.text("red")
                                },
                            ],
                        )?,
                    ),
                ]);
                if (!u.get(row, "killIcon")?.missing())
                    && (!u
                        .send(
                            u.class("survarium.player.KillFeedIcons")?,
                            "bitmap",
                            &[u.get(row, "killIcon")?],
                        )?
                        .missing())
                {
                    u.set(entry, "kill", u.get(row, "killIcon")?)?;
                } else {
                    group = Number(f64::from(u.int(if !u.get(row, "category")?.missing() {
                        u.send(
                            u.class("survarium.controls.FiltersWindow")?,
                            "filterIcon",
                            &[u.get(row, "category")?],
                        )?
                    } else {
                        Number(-1.0)
                    })));
                    if u.compare(group, Number(0.0), Comparison::GreaterEqual) {
                        u.set(entry, "group", group)?;
                    }
                }
                u.send(result, "push", &[entry])?;
            }
        }
        Ok(result)
    }
}

pub mod speed_explanation {
    use super::*;
    pub const SPEED_EXPLANATION: Panel = Panel {
        name: "survarium.player.SpeedExplanation",
        base: "Object",
        interfaces: &["survarium.player.IKitStat"],
        shared: &[],
        instance: &[
            Field("_weight", Kind::Number),
            Field("_parts", Kind::Reference),
            Field("_stamina", Kind::Reference),
            Read("total", get_total),
            Read("percent", get_percent),
            Read("label", get_label),
            Read("value", get_value),
            Read("valueStyle", get_value_style),
            Read("title", get_title),
            Read("titleValue", get_title_value),
            Read("titleStyle", get_title_style),
            Method("rows", rows),
        ],
        start: None,
        create: Some(build),
    };

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.send(
            u.get(this, "_parts")?,
            "total",
            &[u.get(this, "_weight")?],
        )?)))
    }

    fn get_percent(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(u.get(this, "total")?)) * (100.0))],
        )?)))
    }

    fn get_label(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_speed_label")],
            )?,
            Kind::String,
        ))
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_percent"),
                    u.send(u.get(this, "percent")?, "toString", &[])?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn get_value_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Less) {
                u.text("weight_warning")
            } else {
                if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Greater) {
                    u.text("green")
                } else {
                    u.text("highlight")
                }
            },
            Kind::String,
        ))
    }

    fn get_title(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[u.text("st_srp_speed_title"), u.get(this, "titleValue")?],
            )?,
            Kind::String,
        ))
    }

    fn get_title_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_percent"),
                    u.send(u.get(this, "percent")?, "toString", &[])?,
                ],
            )?,
            Kind::String,
        ))
    }

    fn get_title_style(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Greater) {
                u.text("green")
            } else {
                if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Less) {
                    u.text("red")
                } else {
                    u.text("white")
                }
            },
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let sources = u.send(u.get(this, "_parts")?, "sources", &[])?;
        if !u.equals(u.get(this, "_weight")?, Number(0.0)) {
            u.send(
                sources,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("equipment_weight")],
                        )?,
                    ),
                    ("value", u.get(this, "_weight")?),
                ])],
            )?;
        }
        let result = u.send(
            u.class("survarium.player.SourceRows")?,
            "rows",
            &[
                sources,
                Number(11.0),
                u.get(u.class("survarium.Util")?, "signedPercent")?,
            ],
        )?;
        Ok(if u.get(this, "_stamina")?.missing() {
            result
        } else {
            u.send(
                result,
                "concat",
                &[u.send(u.get(this, "_stamina")?, "rows", &[])?],
            )?
        })
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight = Number(u.number(Value::arg(args, 0)));
        let parts = Value::arg(args, 1);
        let stamina = args.get(2).copied().unwrap_or(Null);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_weight", weight)?;
        u.set(this, "_parts", parts)?;
        u.set(this, "_stamina", stamina)?;
        Ok(Undefined)
    }
}

pub mod speed_parts {
    use super::*;
    pub const SPEED_PARTS: Panel = Panel {
        name: "survarium.player.SpeedParts",
        base: "Object",
        interfaces: &[],
        shared: &[Method("skillName", skill_name)],
        instance: &[
            Field("_skills", Kind::Number),
            Field("_bearArms", Kind::Boolean),
            Field("_sources", Kind::Reference),
            Method("withItems", with_items),
            Method("sources", sources),
            Method("total", total),
        ],
        start: None,
        create: Some(build),
    };

    fn with_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);

        let mut item: Value;
        let sources = u.list(&[]);
        if (!u.get(items, "weapon")?.missing())
            && (!((u.truth(u.get(this, "_bearArms")?))
                && (u.compare(
                    u.path(items, &["weapon", "value"])?,
                    Number(0.0),
                    Comparison::Less,
                ))))
        {
            u.send(sources, "push", &[u.get(items, "weapon")?])?;
        }
        {
            let iteration_values = u.get(items, "speed")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                u.send(sources, "push", &[item])?;
            }
        }
        u.construct(
            u.class("survarium.player.SpeedParts")?,
            &[
                Number(
                    (u.number(u.get(this, "_skills")?))
                        - (u.number(u.send(
                            u.class("survarium.player.KitItems")?,
                            "fromBlock",
                            &[u.get(items, "speed")?],
                        )?)),
                ),
                u.get(this, "_bearArms")?,
                sources,
            ],
        )
    }

    fn sources(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let result = u.send(u.get(this, "_sources")?, "concat", &[])?;
        if !u.equals(u.get(this, "_skills")?, Number(0.0)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[Number(208.0)],
                        )?,
                    ),
                    ("value", u.get(this, "_skills")?),
                ])],
            )?;
        }
        Ok(result)
    }

    fn skill_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let name = u.coerce(
            u.send(u.class("survarium.char.SkillNames")?, "get", &[id])?,
            Kind::String,
        );
        Ok(u.coerce(
            if !name.missing() {
                name
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_skills")],
                )?
            },
            Kind::String,
        ))
    }

    fn total(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight = Number(u.number(Value::arg(args, 0)));

        let mut source: Value;
        let mut sum = Number(u.number(u.plus(Number(1.0), weight)));
        {
            let iteration_values = u.send(this, "sources", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                source = u.at(iteration_values, key_of)?;
                sum = Number(u.number(u.plus(sum, u.get(source, "value")?)));
            }
        }
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[Number(0.0), sum],
        )?)))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skills = Number(u.number(Value::arg(args, 0)));
        let bear_arms = Flag(u.truth(Value::arg(args, 1)));
        let sources = Value::arg(args, 2);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_skills", skills)?;
        u.set(this, "_bearArms", bear_arms)?;
        u.set(this, "_sources", sources)?;
        Ok(Undefined)
    }
}

pub mod stamina_parts {
    use super::*;
    pub const STAMINA_PARTS: Panel = Panel {
        name: "survarium.player.StaminaParts",
        base: "Object",
        interfaces: &[],
        shared: &[Method("parse", parse)],
        instance: &[
            Field("_weight", Kind::Number),
            Field("_kit19", Kind::Number),
            Field("_skill67", Kind::Number),
            Field("_items", Kind::Reference),
            Method("withItems", with_items),
            Method("sources", sources),
            Read("total", get_total),
            Read("percent", get_percent),
            Method("heading", heading),
            Method("rows", rows),
        ],
        start: None,
        create: Some(build),
    };

    fn parse(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weight = Number(u.number(Value::arg(args, 0)));
        let kit19 = Number(u.number(Value::arg(args, 1)));
        let skill67 = Number(u.number(Value::arg(args, 2)));
        if ((!(u.truth(u.builtin(Builtin::IsFinite, &[weight])?)))
            || (!(u.truth(u.builtin(Builtin::IsFinite, &[kit19])?))))
            || (!(u.truth(u.builtin(Builtin::IsFinite, &[skill67])?)))
        {
            return Ok(Null);
        }
        u.construct(
            u.class("survarium.player.StaminaParts")?,
            &[weight, kit19, skill67, u.list(&[])],
        )
    }

    fn with_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        u.construct(
            u.class("survarium.player.StaminaParts")?,
            &[
                u.get(this, "_weight")?,
                Number(
                    (u.number(u.get(this, "_kit19")?))
                        - (u.number(u.send(
                            u.class("survarium.player.KitItems")?,
                            "fromBlock",
                            &[u.get(items, "stamina")?, Flag(false)],
                        )?)),
                ),
                Number(
                    (u.number(u.get(this, "_skill67")?))
                        - (u.number(u.send(
                            u.class("survarium.player.KitItems")?,
                            "fromBlock",
                            &[u.get(items, "stamina")?, Flag(true)],
                        )?)),
                ),
                u.send(u.get(items, "stamina")?, "concat", &[])?,
            ],
        )
    }

    fn sources(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let result = u.send(u.get(this, "_items")?, "concat", &[])?;
        if !u.equals(u.get(this, "_kit19")?, Number(0.0)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_skills")],
                        )?,
                    ),
                    ("value", u.get(this, "_kit19")?),
                ])],
            )?;
        }
        if !u.equals(u.get(this, "_skill67")?, Number(0.0)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.player.SpeedParts")?,
                            "skillName",
                            &[Number(201.0)],
                        )?,
                    ),
                    ("value", u.get(this, "_skill67")?),
                ])],
            )?;
        }
        if !u.equals(u.get(this, "_weight")?, Number(0.0)) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("equipment_weight")],
                        )?,
                    ),
                    ("value", u.get(this, "_weight")?),
                ])],
            )?;
        }
        Ok(result)
    }

    fn get_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut source: Value;
        let mut s19 = Number(u.number(u.plus(u.get(this, "_kit19")?, u.get(this, "_weight")?)));
        let mut s67 = Number(u.number(u.get(this, "_skill67")?));
        {
            let iteration_values = u.get(this, "_items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                source = u.at(iteration_values, key_of)?;
                if u.equals(u.get(source, "index")?, Number(67.0)) {
                    s67 = Number(u.number(u.plus(s67, u.get(source, "value")?)));
                } else {
                    s19 = Number(u.number(u.plus(s19, u.get(source, "value")?)));
                }
            }
        }
        Ok(Number(
            (u.number(u.send(
                u.class("Math")?,
                "max",
                &[Number(0.0), u.plus(Number(1.0), s19)],
            )?)) * (u.number(u.send(
                u.class("Math")?,
                "max",
                &[Number(0.0), u.plus(Number(1.0), s67)],
            )?)),
        ))
    }

    fn get_percent(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(u.get(this, "total")?)) * (100.0))],
        )?)))
    }

    fn heading(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let value = u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[
                    u.text("st_srp_unit_percent"),
                    u.send(u.get(this, "percent")?, "toString", &[])?,
                ],
            )?,
            Kind::String,
        );
        Ok(u.record(&[
            (
                "heading",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_weight_sprint_stamina")],
                    )?,
                    u.text(": "),
                    value,
                ]),
            ),
            ("headingValue", value),
            (
                "headingStyle",
                if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Greater) {
                    u.text("red")
                } else {
                    if u.compare(u.get(this, "percent")?, Number(100.0), Comparison::Less) {
                        u.text("green")
                    } else {
                        u.text("white")
                    }
                },
            ),
        ]))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.list(&[u.send(this, "heading", &[])?]),
            "concat",
            &[u.send(
                u.class("survarium.player.SourceRows")?,
                "rows",
                &[
                    u.send(this, "sources", &[])?,
                    Number(16.0),
                    u.get(u.class("survarium.Util")?, "signedPercent")?,
                    Flag(true),
                ],
            )?],
        )
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weight = Number(u.number(Value::arg(args, 0)));
        let kit19 = Number(u.number(Value::arg(args, 1)));
        let skill67 = Number(u.number(Value::arg(args, 2)));
        let items = Value::arg(args, 3);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_weight", weight)?;
        u.set(this, "_kit19", kit19)?;
        u.set(this, "_skill67", skill67)?;
        u.set(this, "_items", items)?;
        Ok(Undefined)
    }
}

pub mod weight_effects {
    use super::*;
    pub const WEIGHT_EFFECTS: Panel = Panel {
        name: "survarium.player.WeightEffects",
        base: "Object",
        interfaces: &["survarium.player.IEffectRows"],
        shared: &[
            Field("WARNING_STYLE", Kind::String),
            Field("WARNING_COLOR", Kind::String),
            Field("SPRINT_ALLOWED", Kind::Int),
            Field("SPRINT_WEIGHT", Kind::Int),
            Field("SPRINT_HEAVYWEIGHT", Kind::Int),
            Method("parse", parse),
            Method("signed", signed),
        ],
        instance: &[
            Field("_movement", Kind::Number),
            Field("_spending", Kind::Number),
            Field("_sprint", Kind::Int),
            Field("_speed", Kind::Reference),
            Field("_limit", Kind::Reference),
            Field("_stamina", Kind::Reference),
            Method("withItems", with_items),
            Read("knowsSpeed", get_knows_speed),
            Read("speed", get_speed),
            Read("speedExplanation", get_speed_explanation),
            Read("slowsMovement", get_slows_movement),
            Read("title", get_title),
            Read("titleValue", get_title_value),
            Read("titleStyle", get_title_style),
            Method("rows", rows),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let movement = Number(u.number(Value::arg(args, 0)));
        let spending = Number(u.number(Value::arg(args, 1)));
        let sprint = Number(u.number(Value::arg(args, 2)));
        let skills = Number(u.number(args.get(3).copied().unwrap_or(Number(f64::NAN))));
        let bear_arms = Number(u.number(args.get(4).copied().unwrap_or(Number(f64::NAN))));
        let base = Number(u.number(args.get(5).copied().unwrap_or(Number(f64::NAN))));
        let limit_skills = Number(u.number(args.get(6).copied().unwrap_or(Number(f64::NAN))));
        let packrat = Number(u.number(args.get(7).copied().unwrap_or(Number(f64::NAN))));
        let spending19 = Number(u.number(args.get(8).copied().unwrap_or(Number(f64::NAN))));
        let spending67 = Number(u.number(args.get(9).copied().unwrap_or(Number(f64::NAN))));

        if ((!(u.truth(u.builtin(Builtin::IsFinite, &[movement])?)))
            || (!(u.truth(u.builtin(Builtin::IsFinite, &[spending])?))))
            || (((!u.equals(sprint, u.get(this, "SPRINT_ALLOWED")?))
                && (!u.equals(sprint, u.get(this, "SPRINT_WEIGHT")?)))
                && (!u.equals(sprint, u.get(this, "SPRINT_HEAVYWEIGHT")?)))
        {
            return Ok(Null);
        }
        let speed = if (u.truth(u.builtin(Builtin::IsFinite, &[skills])?))
            && ((u.equals(bear_arms, Number(0.0))) || (u.equals(bear_arms, Number(1.0))))
        {
            u.construct(
                u.class("survarium.player.SpeedParts")?,
                &[skills, Flag(u.equals(bear_arms, Number(1.0))), u.list(&[])],
            )?
        } else {
            Null
        };
        u.construct(
            u.class("survarium.player.WeightEffects")?,
            &[
                movement,
                spending,
                Number(f64::from(u.int(sprint))),
                speed,
                u.send(
                    u.class("survarium.player.LimitParts")?,
                    "parse",
                    &[base, limit_skills, packrat],
                )?,
                u.send(
                    u.class("survarium.player.StaminaParts")?,
                    "parse",
                    &[spending, spending19, spending67],
                )?,
            ],
        )
    }

    fn with_items(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        u.construct(
            u.class("survarium.player.WeightEffects")?,
            &[
                u.get(this, "_movement")?,
                u.get(this, "_spending")?,
                u.get(this, "_sprint")?,
                if u.get(this, "_speed")?.missing() {
                    Null
                } else {
                    u.send(u.get(this, "_speed")?, "withItems", &[items])?
                },
                if u.get(this, "_limit")?.missing() {
                    Null
                } else {
                    u.send(u.get(this, "_limit")?, "withItems", &[items])?
                },
                if u.get(this, "_stamina")?.missing() {
                    Null
                } else {
                    u.send(u.get(this, "_stamina")?, "withItems", &[items])?
                },
            ],
        )
    }

    fn get_knows_speed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_speed")?.missing()))
    }

    fn get_speed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(if u.get(this, "_speed")?.missing() {
            Number(f64::NAN)
        } else {
            u.send(
                u.get(this, "_speed")?,
                "total",
                &[u.get(this, "_movement")?],
            )?
        })))
    }

    fn get_speed_explanation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if u.get(this, "_speed")?.missing() {
            Null
        } else {
            u.construct(
                u.class("survarium.player.SpeedExplanation")?,
                &[
                    u.get(this, "_movement")?,
                    u.get(this, "_speed")?,
                    u.get(this, "_stamina")?,
                ],
            )?
        })
    }

    fn get_slows_movement(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "_movement")?,
            Number(0.0),
            Comparison::Less,
        )))
    }

    fn get_title(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_weight_title")],
            )?,
            Kind::String,
        ))
    }

    fn get_title_value(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn get_title_style(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn signed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let bad = Flag(u.truth(Value::arg(args, 1)));
        Ok(u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "styledChar",
                &[
                    u.send(u.class("survarium.Util")?, "signedPercent", &[value])?,
                    if u.truth(bad) {
                        u.text("red")
                    } else {
                        u.text("white")
                    },
                ],
            )?,
            Kind::String,
        ))
    }

    fn rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut result = u.list(&[u.record(&[
            ("icon", Number(11.0)),
            (
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_weight_speed")],
                )?,
            ),
            (
                "value",
                u.send(
                    u.class("survarium.player.WeightEffects")?,
                    "signed",
                    &[
                        u.get(this, "_movement")?,
                        Flag(u.compare(u.get(this, "_movement")?, Number(0.0), Comparison::Less)),
                    ],
                )?,
            ),
        ])]);
        if !u.equals(
            u.get(this, "_sprint")?,
            u.get(
                u.class("survarium.player.WeightEffects")?,
                "SPRINT_HEAVYWEIGHT",
            )?,
        ) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("icon", Number(16.0)),
                    (
                        "label",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_weight_sprint_stamina")],
                        )?,
                    ),
                    (
                        "value",
                        u.send(
                            u.class("survarium.player.WeightEffects")?,
                            "signed",
                            &[
                                u.get(this, "_spending")?,
                                Flag(u.compare(
                                    u.get(this, "_spending")?,
                                    Number(0.0),
                                    Comparison::Greater,
                                )),
                            ],
                        )?,
                    ),
                ])],
            )?;
        }
        if !u.equals(
            u.get(this, "_sprint")?,
            u.get(u.class("survarium.player.WeightEffects")?, "SPRINT_ALLOWED")?,
        ) {
            u.send(
                result,
                "push",
                &[u.record(&[
                    ("icon", Number(11.0)),
                    (
                        "label",
                        u.send(
                            u.class("survarium.Util")?,
                            "styledChar",
                            &[
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[
                                        if u.equals(
                                            u.get(this, "_sprint")?,
                                            u.get(
                                                u.class("survarium.player.WeightEffects")?,
                                                "SPRINT_WEIGHT",
                                            )?,
                                        ) {
                                            u.text("st_srp_weight_no_sprint_limit")
                                        } else {
                                            u.text("st_srp_weight_no_sprint_heavyweight")
                                        },
                                    ],
                                )?,
                                u.text("red"),
                            ],
                        )?,
                    ),
                ])],
            )?;
        }
        if !u.get(this, "_limit")?.missing() {
            result = u.send(
                result,
                "concat",
                &[u.send(u.get(this, "_limit")?, "rows", &[])?],
            )?;
        }
        Ok(result)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WARNING_STYLE", u.text("weight_warning"))?;
        u.set(this, "WARNING_COLOR", u.text("#F18A78"))?;
        u.set(this, "SPRINT_WEIGHT", Number(1.0))?;
        u.set(this, "SPRINT_HEAVYWEIGHT", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let movement = Number(u.number(Value::arg(args, 0)));
        let spending = Number(u.number(Value::arg(args, 1)));
        let sprint = Number(f64::from(u.int(Value::arg(args, 2))));
        let speed = Value::arg(args, 3);
        let limit = Value::arg(args, 4);
        let stamina = args.get(5).copied().unwrap_or(Null);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_stamina", stamina)?;
        u.set(this, "_movement", movement)?;
        u.set(this, "_spending", spending)?;
        u.set(this, "_sprint", sprint)?;
        u.set(this, "_speed", speed)?;
        u.set(this, "_limit", limit)?;
        Ok(Undefined)
    }
}

pub mod weight_indicator {
    use super::*;
    pub const WEIGHT_INDICATOR: Panel = Panel {
        name: "survarium.player.WeightIndicator",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_widget", Kind::Reference),
            Field("_tip", Kind::Reference),
            Field("_current", Kind::Number),
            Field("_maximum", Kind::Number),
            Field("_effects", Kind::Reference),
            Field("_speed", Kind::Reference),
            Field("_regeneration", Kind::Reference),
            Field("_regenerationStat", Kind::Reference),
            Method("update", update),
            Method("refresh", refresh),
        ],
        start: None,
        create: Some(build),
    };

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let current = Number(u.number(Value::arg(args, 0)));
        let maximum = Number(u.number(Value::arg(args, 1)));
        let effects = Value::arg(args, 2);
        let regeneration = args.get(3).copied().unwrap_or(Null);
        u.set(this, "_current", current)?;
        u.set(this, "_maximum", maximum)?;
        u.set(this, "_effects", effects)?;
        u.set(this, "_regenerationStat", regeneration)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let style = u.coerce(
            if u.compare(
                u.get(this, "_current")?,
                u.get(this, "_maximum")?,
                Comparison::GreaterEqual,
            ) {
                u.text("red")
            } else {
                if (!u.get(this, "_effects")?.missing())
                    && (u.truth(u.path(this, &["_effects", "slowsMovement"])?))
                {
                    u.text("weight_warning")
                } else {
                    u.text("highlight")
                }
            },
            Kind::String,
        );
        u.set(
            u.path(this, &["_widget", "textFieldValue"])?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.set(
            u.path(this, &["_widget", "textFieldValue"])?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[
                        u.send(
                            u.class("survarium.Util")?,
                            "fixed",
                            &[u.get(this, "_current")?, Number(2.0), Flag(true)],
                        )?,
                        style,
                    ],
                )?,
                u.text(" / "),
                u.send(
                    u.class("survarium.Util")?,
                    "getNumberString",
                    &[u.get(this, "_maximum")?],
                )?,
            ]),
        )?;
        u.set(
            u.path(this, &["_widget", "progress_indicator"])?,
            "maximum",
            u.get(this, "_maximum")?,
        )?;
        u.set(
            u.path(this, &["_widget", "progress_indicator"])?,
            "value",
            u.get(this, "_current")?,
        )?;
        u.send(
            u.get(this, "_tip")?,
            "updateEffects",
            &[u.get(this, "_effects")?],
        )?;
        u.send(
            u.get(this, "_speed")?,
            "update",
            &[if !u.get(this, "_effects")?.missing() {
                u.path(this, &["_effects", "speedExplanation"])?
            } else {
                Null
            }],
        )?;
        u.send(
            u.get(this, "_regeneration")?,
            "update",
            &[u.get(this, "_regenerationStat")?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let widget = Value::arg(args, 0);
        let left = Number(u.number(Value::arg(args, 1)));

        u.base_init(this, "Object", &[])?;
        u.set(this, "_widget", widget)?;
        u.send(
            u.class("survarium.player.KitStatIndicator")?,
            "evenSides",
            &[widget],
        )?;
        u.set(
            this,
            "_regeneration",
            u.construct(
                u.class("survarium.player.KitStatIndicator")?,
                &[widget, u.text("regeneration"), left],
            )?,
        )?;
        u.set(
            this,
            "_speed",
            u.construct(
                u.class("survarium.player.KitStatIndicator")?,
                &[
                    widget,
                    u.text("speed"),
                    Number(
                        (u.number(u.plus(
                            left,
                            u.get(
                                u.send(
                                    u.class("survarium.player.KitStatIndicator")?,
                                    "boxOf",
                                    &[widget],
                                )?,
                                "x",
                            )?,
                        ))) / (2.0),
                    ),
                ],
            )?,
        )?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            this,
            "_tip",
            u.construct(u.class("survarium.player.WeightTip")?, &[])?,
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["_tip", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(widget, "width")?,
                u.get(widget, "height")?,
            ],
        )?;
        u.send(u.path(this, &["_tip", "graphics"])?, "endFill", &[])?;
        u.send(holder, "addChild", &[u.get(this, "_tip")?])?;
        u.send(widget, "addChild", &[holder])?;
        u.send(u.get(this, "_tip")?, "validateNow", &[])?;
        Ok(Undefined)
    }
}

pub mod weight_tip {
    use super::*;
    pub const WEIGHT_TIP: Panel = Panel {
        name: "survarium.player.WeightTip",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("updateEffects", update_effects),
            Method("showTip", show_tip),
            Method("placeTip", place_tip),
        ],
        start: None,
        create: Some(build),
    };

    fn update_effects(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let effects = Value::arg(args, 0);

        let shown = Flag(u.truth({
            let test = Flag(!u.get(this, "_tip_content")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.path(this, &["_tip_content", "parent"])?.missing())
            }
        }));
        if (u.truth(shown)) || (effects.missing()) {
            u.send(this, "handleDeleted", &[Null])?;
        }
        u.set(this, "tipEnabled", Flag(!effects.missing()))?;
        u.set(
            this,
            "tipData",
            if effects.missing() {
                Null
            } else {
                u.record(&[("effects", effects)])
            },
        )?;
        if (u.truth(shown)) && (u.truth(u.get(this, "tipEnabled")?)) {
            u.send(this, "showTip", &[])?;
        }
        Ok(Undefined)
    }

    fn show_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        u.base_send(this, "scaleform.clik.controls.ToolTip", "showTip", &[e])?;
        if (u.get(this, "_tip_content")?.missing())
            || (u.path(this, &["_tip_content", "parent"])?.missing())
        {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_tip_content")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "placeTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "placeTip", &[])?;
        Ok(Undefined)
    }

    fn place_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.get(this, "_tip_content")?.missing())
            || (u.path(this, &["_tip_content", "parent"])?.missing()))
            || (u.get(this, "stage")?.missing())
        {
            return Ok(Undefined);
        }
        let corner = u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "stageWidth"])?,
                    u.path(this, &["stage", "stageHeight"])?,
                ],
            )?],
        )?;
        let mouse = u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "mouseX"])?,
                    u.path(this, &["stage", "mouseY"])?,
                ],
            )?],
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.plus(u.get(mouse, "x")?, Number(20.0)),
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            u.plus(u.get(mouse, "y")?, Number(20.0)),
        )?;
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "x"])?,
                u.path(this, &["_tip_content", "width"])?,
            ),
            u.get(corner, "x")?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "x",
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(4.0),
                        u.plus(
                            Number(
                                (u.number(u.get(mouse, "x")?))
                                    - (u.number(u.path(this, &["_tip_content", "width"])?)),
                            ),
                            Number(4.0),
                        ),
                    ],
                )?,
            )?;
        }
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "y"])?,
                u.path(this, &["_tip_content", "height"])?,
            ),
            u.get(corner, "y")?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "y",
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(4.0),
                        Number(
                            ((u.number(u.get(mouse, "y")?))
                                - (u.number(u.path(this, &["_tip_content", "height"])?)))
                                - (4.0),
                        ),
                    ],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ToolTip", &[])?;
        u.set(
            this,
            "_tooltipRenderer",
            u.class("survarium.player.WeightTipRenderer")?,
        )?;
        Ok(Undefined)
    }
}

pub mod weight_tip_renderer {
    use super::*;
    pub const WEIGHT_TIP_RENDERER: Panel = Panel {
        name: "survarium.player.WeightTipRenderer",
        base: "scaleform.clik.controls.TipRenderer",
        interfaces: &[],
        shared: &[
            Field("ICON", Kind::Number),
            Field("GAP", Kind::Number),
            Field("VALUE_GAP", Kind::Number),
            Field("GLYPH", Kind::Reference),
            Field("KILL_WIDTH", Kind::Number),
            Field("EMBLEM", Kind::Reference),
            Field("_tint", Kind::Reference),
            Method("iconTint", icon_tint),
            Method("glyphBounds", glyph_bounds),
        ],
        instance: &[
            Field("_background", Kind::Reference),
            Field("_body", Kind::Reference),
            Field("_heading", Kind::Reference),
            Field("_rows", Kind::Reference),
            Field("_values", Kind::Reference),
            Field("_valueColumn", Kind::Reference),
            Field("_valueFields", Kind::Reference),
            Field("_skin", Kind::Reference),
            Field("_sectionSkins", Kind::Reference),
            Field("_sections", Kind::Reference),
            Field("_groups", Kind::Reference),
            Field("_groupHolders", Kind::Reference),
            Field("_drawn", Kind::Reference),
            Field("_pitch", Kind::Number),
            Field("_laidOut", Kind::Boolean),
            Method("onAdded", on_added),
            Method("onRemoved", on_removed),
            Method("colourHeading", colour_heading),
            Method("oneLine", one_line),
            Method("killIcon", kill_icon),
            Method("treeIcon", tree_icon),
            Method("groupIcon", group_icon),
            Method("fitGroups", fit_groups),
            Method("invalidateData", invalidate_data),
            Method("prepare", prepare),
            Method("placeHeading", place_heading),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn on_added(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "prepare")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_removed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "prepare")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn colour_heading(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let part = u.coerce(Value::arg(args, 1), Kind::String);
        let style_name = u.coerce(Value::arg(args, 2), Kind::String);

        let mut row: Value;

        if (part.missing()) || (!u.get(field, "styleSheet")?.missing()) {
            return Ok(Undefined);
        }
        let mut rows = Null;
        {
            let iteration_values = u.get(this, "_rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if !row.missing() {
                    rows = u.path(row, &["textFieldLabel", "styleSheet"])?;
                    break;
                }
            }
        }
        if rows.missing() {
            return Ok(Undefined);
        }
        let at = Number(f64::from(u.int(u.send(
            u.get(field, "text")?,
            "lastIndexOf",
            &[part],
        )?)));
        let style = u.send(rows, "getStyle", &[style_name])?;
        if ((u.compare(at, Number(0.0), Comparison::Less)) || (style.missing()))
            || (u.get(style, "color")?.missing())
        {
            return Ok(Undefined);
        }
        let format = u.construct(u.class("TextFormat")?, &[])?;
        u.set(
            format,
            "color",
            Number(f64::from(u.int(u.plus(
                u.text("0x"),
                u.send(
                    u.string(u.get(style, "color")?),
                    "replace",
                    &[u.text("#"), u.text("")],
                )?,
            )) as u32)),
        )?;
        u.send(
            field,
            "setTextFormat",
            &[format, at, u.plus(at, u.get(part, "length")?)],
        )?;
        Ok(Undefined)
    }

    fn one_line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        u.set(u.get(row, "textFieldLabel")?, "wordWrap", Flag(false))?;
        Ok(Undefined)
    }

    fn kill_icon(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let icon = Number(f64::from(u.int(Value::arg(args, 0))));

        let image = u.construct(
            u.class("Bitmap")?,
            &[
                u.send(
                    u.class("survarium.player.KillFeedIcons")?,
                    "bitmap",
                    &[icon],
                )?,
                u.text("auto"),
                Flag(true),
            ],
        )?;
        u.set(
            u.get(image, "transform")?,
            "colorTransform",
            u.send(
                u.class("survarium.player.WeightTipRenderer")?,
                "iconTint",
                &[],
            )?,
        )?;
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(
                    (u.number(
                        u.get(u.class("survarium.player.WeightTipRenderer")?, "KILL_WIDTH")?,
                    )) / (u.number(u.get(image, "width")?)),
                ),
                Number(
                    (u.number(u.path(
                        u.class("survarium.player.WeightTipRenderer")?,
                        &["GLYPH", "height"],
                    )?)) / (u.number(u.get(image, "height")?)),
                ),
            ],
        )?));
        u.set(image, "scaleX", u.set(image, "scaleY", scale)?)?;
        u.set(
            image,
            "x",
            u.plus(
                u.path(
                    u.class("survarium.player.WeightTipRenderer")?,
                    &["GLYPH", "x"],
                )?,
                Number(
                    ((u.number(
                        u.get(u.class("survarium.player.WeightTipRenderer")?, "KILL_WIDTH")?,
                    )) - (u.number(u.get(image, "width")?)))
                        / (2.0),
                ),
            ),
        )?;
        u.set(
            image,
            "y",
            u.plus(
                u.path(
                    u.class("survarium.player.WeightTipRenderer")?,
                    &["GLYPH", "y"],
                )?,
                Number(
                    ((u.number(u.path(
                        u.class("survarium.player.WeightTipRenderer")?,
                        &["GLYPH", "height"],
                    )?)) - (u.number(u.get(image, "height")?)))
                        / (2.0),
                ),
            ),
        )?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "name", u.plus(u.text("kill"), icon))?;
        u.send(holder, "addChild", &[image])?;
        Ok(holder)
    }

    fn tree_icon(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let tree = Number(f64::from(u.int(Value::arg(args, 0))));

        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "name", u.plus(u.text("tree"), tree))?;
        u.send(
            holder,
            "addChild",
            &[u.send(
                u.class("survarium.char.TreeEmblem")?,
                "fitted",
                &[
                    tree,
                    u.get(u.class("survarium.player.WeightTipRenderer")?, "EMBLEM")?,
                    u.send(
                        u.class("survarium.player.WeightTipRenderer")?,
                        "iconTint",
                        &[],
                    )?,
                ],
            )?],
        )?;
        Ok(holder)
    }

    fn icon_tint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut x: Value;
        let mut argb: Value;
        if !u.get(this, "_tint")?.missing() {
            return u.get(this, "_tint");
        }
        let icons = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("modifiers")],
        )?;
        let pixels = if !icons.missing() {
            u.path(
                u.send(icons, "getIcon", &[Number(11.0)])?,
                &["bitmap", "bitmapData"],
            )?
        } else {
            Null
        };
        let mut r = Number(0.0);
        let mut g = Number(0.0);
        let mut b = Number(0.0);
        let mut n = Number(0.0);
        let mut y = Number(0.0);
        while (!pixels.missing()) && (u.compare(y, u.get(pixels, "height")?, Comparison::Less)) {
            u.iteration()?;
            x = Number(0.0);
            while u.compare(x, u.get(pixels, "width")?, Comparison::Less) {
                u.iteration()?;
                argb = Number(f64::from(
                    u.int(u.send(pixels, "getPixel32", &[x, y])?) as u32
                ));
                if u.compare(
                    Number(f64::from((u.int(argb) as u32).wrapping_shr(24_i32 as u32))),
                    Number(240.0),
                    Comparison::Less,
                ) {
                    x = Number(f64::from(u.int(Number((u.number(x)) + 1.0))));
                    continue;
                }
                r = Number(u.number(u.plus(
                    r,
                    Number(f64::from(
                        u.int(Number(f64::from((u.int(argb)).wrapping_shr(16_i32 as u32))))
                            & 255_i32,
                    )),
                )));
                g = Number(u.number(u.plus(
                    g,
                    Number(f64::from(
                        u.int(Number(f64::from((u.int(argb)).wrapping_shr(8_i32 as u32))))
                            & 255_i32,
                    )),
                )));
                b = Number(u.number(u.plus(b, Number(f64::from(u.int(argb) & 255_i32)))));
                n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
                x = Number(f64::from(u.int(Number((u.number(x)) + 1.0))));
            }
            y = Number(f64::from(u.int(Number((u.number(y)) + 1.0))));
        }
        u.set(
            this,
            "_tint",
            if u.equals(n, Number(0.0)) {
                u.construct(u.class("ColorTransform")?, &[])?
            } else {
                u.construct(
                    u.class("ColorTransform")?,
                    &[
                        Number(((u.number(r)) / (u.number(n))) / (255.0)),
                        Number(((u.number(g)) / (u.number(n))) / (255.0)),
                        Number(((u.number(b)) / (u.number(n))) / (255.0)),
                    ],
                )?
            },
        )?;
        u.get(this, "_tint")
    }

    fn group_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let i = Number(f64::from(u.int(Value::arg(args, 0))));
        let group = Number(f64::from(u.int(Value::arg(args, 1))));

        let filter = u.at(u.get(this, "_groups")?, i)?;
        u.send(this, "removeChild", &[filter])?;
        u.set(
            filter,
            "mouseEnabled",
            u.set(filter, "mouseChildren", Flag(false))?,
        )?;
        u.send(
            filter,
            "setData",
            &[u.record(&[
                ("icon", group),
                ("tip", u.text("")),
                ("selected", Flag(false)),
                ("enabled", Flag(true)),
            ])],
        )?;
        u.send(filter, "validateNow", &[])?;
        u.set(filter, "visible", Flag(true))?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "name", u.plus(u.text("group"), group))?;
        u.send(holder, "addChild", &[filter])?;
        u.send(u.get(this, "_groupHolders")?, "push", &[holder])?;
        Ok(holder)
    }

    fn fit_groups(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut holder: Value;
        let mut filter: Value;
        let mut c: Value;
        let mut drawn: Value;
        let mut last: Value;
        let mut scale: Value;
        let mut settled = Flag(true);
        {
            let iteration_values = u.get(this, "_groupHolders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                holder = u.at(iteration_values, key_of)?;
                filter = u.cast(
                    u.send(holder, "getChildAt", &[Number(0.0)])?,
                    u.class("MovieClip")?,
                );
                if ((u.get(filter, "itemIcon")?.missing()) || (u.get(filter, "data")?.missing()))
                    || (!u.equals(
                        u.path(filter, &["itemIcon", "currentFrame"])?,
                        u.plus(Number(300.0), u.path(filter, &["data", "icon"])?),
                    ))
                {
                    return Ok(Flag(false));
                }
                c = Number(0.0);
                while u.compare(c, u.get(filter, "numChildren")?, Comparison::Less) {
                    u.iteration()?;
                    if !u.equals(
                        u.send(filter, "getChildAt", &[c])?,
                        u.get(filter, "itemIcon")?,
                    ) {
                        u.set(u.send(filter, "getChildAt", &[c])?, "visible", Flag(false))?;
                    }
                    c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
                }
                drawn = u.send(
                    u.class("survarium.player.WeightTipRenderer")?,
                    "glyphBounds",
                    &[filter],
                )?;
                c = Number(0.0);
                while u.compare(
                    c,
                    u.path(filter, &["itemIcon", "numChildren"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    u.set(
                        u.send(u.get(filter, "itemIcon")?, "getChildAt", &[c])?,
                        "visible",
                        u.send(
                            u.send(
                                u.send(u.get(filter, "itemIcon")?, "getChildAt", &[c])?,
                                "getBounds",
                                &[filter],
                            )?,
                            "equals",
                            &[drawn],
                        )?,
                    )?;
                    c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
                }
                last = u.at(u.get(this, "_drawn")?, holder)?;
                u.put(u.get(this, "_drawn")?, holder, drawn)?;
                if (((u.compare(u.get(drawn, "width")?, Number(0.0), Comparison::LessEqual))
                    || (u.compare(u.get(drawn, "height")?, Number(0.0), Comparison::LessEqual)))
                    || (last.missing()))
                    || (!(u.truth(u.send(last, "equals", &[drawn])?)))
                {
                    settled = Flag(false);
                    continue;
                }
                scale = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(u.path(
                                u.class("survarium.player.WeightTipRenderer")?,
                                &["GLYPH", "width"],
                            )?)) / (u.number(u.get(drawn, "width")?)),
                        ),
                        Number(
                            (u.number(u.path(
                                u.class("survarium.player.WeightTipRenderer")?,
                                &["GLYPH", "height"],
                            )?)) / (u.number(u.get(drawn, "height")?)),
                        ),
                    ],
                )?));
                u.set(filter, "scaleX", u.set(filter, "scaleY", scale)?)?;
                u.set(
                    filter,
                    "x",
                    Number(
                        (u.number(u.plus(
                            u.path(
                                u.class("survarium.player.WeightTipRenderer")?,
                                &["GLYPH", "x"],
                            )?,
                            Number(
                                ((u.number(u.path(
                                    u.class("survarium.player.WeightTipRenderer")?,
                                    &["GLYPH", "width"],
                                )?)) - ((u.number(u.get(drawn, "width")?)) * (u.number(scale))))
                                    / (2.0),
                            ),
                        ))) - ((u.number(u.get(drawn, "x")?)) * (u.number(scale))),
                    ),
                )?;
                u.set(
                    filter,
                    "y",
                    Number(
                        (u.number(u.plus(
                            u.path(
                                u.class("survarium.player.WeightTipRenderer")?,
                                &["GLYPH", "y"],
                            )?,
                            Number(
                                ((u.number(u.path(
                                    u.class("survarium.player.WeightTipRenderer")?,
                                    &["GLYPH", "height"],
                                )?)) - ((u.number(u.get(drawn, "height")?)) * (u.number(scale))))
                                    / (2.0),
                            ),
                        ))) - ((u.number(u.get(drawn, "y")?)) * (u.number(scale))),
                    ),
                )?;
            }
        }
        Ok(Flag(u.truth(settled)))
    }

    fn glyph_bounds(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let filter = Value::arg(args, 0);

        let mut b: Value;
        let icon = u.get(filter, "itemIcon")?;
        let mut best = Null;
        let mut c = Number(0.0);
        while u.compare(c, u.get(icon, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            b = u.send(u.send(icon, "getChildAt", &[c])?, "getBounds", &[filter])?;
            if (best.missing())
                || (u.compare(
                    Number((u.number(u.get(b, "width")?)) * (u.number(u.get(b, "height")?))),
                    Number((u.number(u.get(best, "width")?)) * (u.number(u.get(best, "height")?))),
                    Comparison::Greater,
                ))
            {
                best = b;
            }
            c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
        }
        Ok(if !best.missing() {
            best
        } else {
            u.construct(u.class("Rectangle")?, &[])?
        })
    }

    fn invalidate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "stage")?.missing() {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "prepare")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn prepare(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut section: Value;
        let mut native_row: Value;
        let mut value_row: Value;
        let mut filter: Value;
        let mut pending: Value;
        let mut skin: Value;
        let mut source: Value;
        let mut divider: Value;

        let mut pieces = Null;

        let mut any: Value;

        let mut entry: Value;
        let mut heading: Value;
        let mut row: Value;
        let mut label_end: Value;
        let mut value: Value;
        let mut field: Value;
        let mut section_heading: Value;
        if u.get(this, "_data")?.missing() {
            return Ok(Undefined);
        }
        let effects = u.cast(
            u.path(this, &["_data", "effects"])?,
            u.class("survarium.player.IEffectRows")?,
        );
        if effects.missing() {
            return Err(Fault::Rejected);
        }
        if !u.get(this, "_skin")?.missing() {
            if (u.path(this, &["_skin", "criticalSeparator"])?.missing())
                || (u
                    .path(this, &["_skin", "criticalSeparator", "textField"])?
                    .missing())
            {
                return Ok(Undefined);
            }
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
            u.send(this, "addChild", &[u.get(this, "_background")?])?;
            u.send(this, "addChild", &[u.get(this, "_body")?])?;
            u.send(this, "addChild", &[u.get(this, "_heading")?])?;
            u.send(this, "removeChild", &[u.get(this, "_skin")?])?;
            u.set(this, "_skin", Null)?;
            {
                let iteration_values = u.send(effects, "rows", &[])?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    item = u.at(iteration_values, key_of)?;
                    if !u.get(item, "heading")?.missing() {
                        section = u.send(
                            u.class("survarium.controls.ItemInfoRenderer")?,
                            "warningSkin",
                            &[],
                        )?;
                        u.send(this, "addChild", &[section])?;
                        u.send(u.get(this, "_sectionSkins")?, "push", &[section])?;
                        u.send(u.get(this, "_rows")?, "push", &[Null])?;
                        u.send(u.get(this, "_values")?, "push", &[Null])?;
                        u.send(u.get(this, "_groups")?, "push", &[Null])?;
                        continue;
                    }
                    native_row = u.construct(u.class("SrvModifierLabeledRenderer")?, &[])?;
                    u.send(this, "addChild", &[native_row])?;
                    u.send(u.get(this, "_rows")?, "push", &[native_row])?;
                    value_row = Null;
                    if !u.get(item, "value")?.missing() {
                        value_row = u.construct(u.class("SrvModifierLabeledRenderer")?, &[])?;
                        u.send(u.get(this, "_valueColumn")?, "addChild", &[value_row])?;
                    }
                    u.send(u.get(this, "_values")?, "push", &[value_row])?;
                    filter = Null;
                    if !u.get(item, "group")?.missing() {
                        filter = u.construct(u.class("FilterItemCatRenderer")?, &[])?;
                        u.set(filter, "visible", Flag(false))?;
                        u.send(this, "addChild", &[filter])?;
                    }
                    u.send(u.get(this, "_groups")?, "push", &[filter])?;
                }
            }
            u.send(this, "addChild", &[u.get(this, "_valueColumn")?])?;
            return Ok(Undefined);
        }
        {
            let iteration_values =
                u.send(u.get(this, "_rows")?, "concat", &[u.get(this, "_values")?])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                pending = u.at(iteration_values, key_of)?;
                if (!pending.missing())
                    && ((u.get(pending, "textFieldLabel")?.missing())
                        || (u.get(pending, "iconContainer")?.missing()))
                {
                    return Ok(Undefined);
                }
            }
        }
        {
            let iteration_values = u.get(this, "_sectionSkins")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skin = u.at(iteration_values, key_of)?;
                if (u.get(skin, "criticalSeparator")?.missing())
                    || (u.path(skin, &["criticalSeparator", "textField"])?.missing())
                {
                    return Ok(Undefined);
                }
            }
        }
        {
            let iteration_values = u.get(this, "_groups")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                source = u.at(iteration_values, key_of)?;
                if (!source.missing()) && (u.get(source, "itemIcon")?.missing()) {
                    return Ok(Undefined);
                }
            }
        }
        if u.truth(u.get(this, "_laidOut")?) {
            if !(u.truth(u.send(this, "fitGroups", &[])?)) {
                return Ok(Undefined);
            }
            u.set(this, "alpha", Number(1.0))?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "prepare")?,
                ],
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "RESIZE")?])?],
            )?;
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(this, "_sectionSkins")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skin = u.at(iteration_values, key_of)?;
                divider = u.get(skin, "criticalSeparator")?;
                u.set(divider, "visible", Flag(true))?;
                u.send(this, "addChild", &[divider])?;
                u.send(this, "removeChild", &[skin])?;
                u.send(u.get(this, "_sections")?, "push", &[divider])?;
            }
        }
        u.set(this, "_sectionSkins", u.list(&[]))?;
        u.set(u.get(this, "_heading")?, "visible", Flag(true))?;
        u.set(
            u.path(this, &["_heading", "textField"])?,
            "text",
            u.get(effects, "title")?,
        )?;
        u.send(
            this,
            "colourHeading",
            &[
                u.path(this, &["_heading", "textField"])?,
                u.get(effects, "titleValue")?,
                u.get(effects, "titleStyle")?,
            ],
        )?;
        let icons = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("modifiers")],
        )?;
        if icons.missing() {
            return Err(Fault::Rejected);
        }
        let mut w = Number(u.number(u.plus(u.path(this, &["_heading", "width"])?, Number(12.0))));
        let mut y = Number(u.number(u.send(
            this,
            "placeHeading",
            &[u.get(this, "_heading")?, Number(2.0)],
        )?));
        if u.is(effects, u.class("survarium.player.KitSetBonus")?) {
            pieces = u.send(
                u.get(
                    u.cast(effects, u.class("survarium.player.KitSetBonus")?),
                    "progress",
                )?,
                "icons",
                &[Number(330.0)],
            )?;
            u.set(
                pieces,
                "y",
                u.plus(
                    y,
                    u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?,
                ),
            )?;
            u.send(this, "addChild", &[pieces])?;
            w = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[w, u.plus(u.get(pieces, "width")?, Number(16.0))],
            )?));
            y = Number(u.number(u.plus(
                y,
                u.plus(
                    u.get(pieces, "height")?,
                    Number(
                        (u.number(u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?))
                            * (3.0),
                    ),
                ),
            )));
        }
        let entries = u.send(effects, "rows", &[])?;
        let mut next_section = Number(0.0);
        let mut wide = Flag(false);
        {
            let iteration_values = entries;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                any = u.at(iteration_values, key_of)?;
                if !u.get(any, "kill")?.missing() {
                    wide = Flag(true);
                }
            }
        }
        let extra = Number(u.number(if u.truth(wide) {
            Number(
                (u.number(u.get(u.class("survarium.player.WeightTipRenderer")?, "KILL_WIDTH")?))
                    - (u.number(u.path(
                        u.class("survarium.player.WeightTipRenderer")?,
                        &["GLYPH", "width"],
                    )?)),
            )
        } else {
            Number(0.0)
        }));
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_rows", "length"])?, Comparison::Less) {
            u.iteration()?;
            entry = u.at(entries, i)?;
            if !u.get(entry, "heading")?.missing() {
                heading = u.at(u.get(this, "_sections")?, {
                    let prior = next_section;
                    next_section = Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                    prior
                })?;
                u.set(
                    u.get(heading, "textField")?,
                    "text",
                    u.get(entry, "heading")?,
                )?;
                u.send(
                    this,
                    "colourHeading",
                    &[
                        u.get(heading, "textField")?,
                        u.get(entry, "headingValue")?,
                        u.get(entry, "headingStyle")?,
                    ],
                )?;
                y = Number(u.number(u.send(this, "placeHeading", &[heading, y])?));
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            row = u.at(u.get(this, "_rows")?, i)?;
            u.send(row, "validateNow", &[])?;
            u.set(
                row,
                "data",
                u.record(&[
                    (
                        "icon",
                        if !u.get(entry, "kill")?.missing() {
                            u.send(this, "killIcon", &[u.get(entry, "kill")?])?
                        } else {
                            if !u.get(entry, "group")?.missing() {
                                u.send(this, "groupIcon", &[i, u.get(entry, "group")?])?
                            } else {
                                if !u.get(entry, "tree")?.missing() {
                                    u.send(this, "treeIcon", &[u.get(entry, "tree")?])?
                                } else {
                                    u.send(icons, "getIcon", &[u.get(entry, "icon")?])?
                                }
                            }
                        },
                    ),
                    ("label", u.get(entry, "label")?),
                ]),
            )?;
            u.send(row, "validateNow", &[])?;
            u.send(this, "oneLine", &[row])?;
            if u.compare(extra, Number(0.0), Comparison::Greater) {
                {
                    let target_obj = u.get(row, "textFieldLabel")?;
                    u.set(
                        target_obj,
                        "x",
                        u.plus(
                            u.get(target_obj, "x")?,
                            Number(
                                (u.number(extra))
                                    * (u.number(u.path(row, &["iconContainer", "scaleX"])?)),
                            ),
                        ),
                    )?
                };
                if u.get(entry, "kill")?.missing() {
                    {
                        let target_obj = u.get(row, "iconContainer")?;
                        u.set(
                            target_obj,
                            "x",
                            u.plus(
                                u.get(target_obj, "x")?,
                                Number(
                                    ((u.number(extra)) / (2.0))
                                        * (u.number(u.path(row, &["iconContainer", "scaleX"])?)),
                                ),
                            ),
                        )?
                    };
                }
            }
            u.set(row, "x", Number(8.0))?;
            u.set(row, "y", y)?;
            label_end = Number(u.number(u.add(&[
                u.get(row, "x")?,
                u.path(row, &["textFieldLabel", "x"])?,
                u.path(row, &["textFieldLabel", "textWidth"])?,
            ])));
            value = u.at(u.get(this, "_values")?, i)?;
            if !value.missing() {
                u.send(value, "validateNow", &[])?;
                u.set(
                    value,
                    "data",
                    u.record(&[("icon", Null), ("label", u.get(entry, "value")?)]),
                )?;
                u.send(value, "validateNow", &[])?;
                u.send(this, "oneLine", &[value])?;
                field = u.get(value, "textFieldLabel")?;
                u.send(u.get(this, "_valueColumn")?, "removeChild", &[value])?;
                u.send(u.get(this, "_valueColumn")?, "addChild", &[field])?;
                u.set(
                    field,
                    "y",
                    u.plus(u.get(row, "y")?, u.path(row, &["textFieldLabel", "y"])?),
                )?;
                u.send(u.get(this, "_valueFields")?, "push", &[field])?;
                label_end = Number(u.number(u.plus(
                    label_end,
                    u.plus(
                        u.get(u.class("survarium.player.WeightTipRenderer")?, "VALUE_GAP")?,
                        u.get(field, "textWidth")?,
                    ),
                )));
            }
            w = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[w, u.plus(label_end, Number(12.0))],
            )?));
            if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_pitch")?])?) {
                u.set(
                    this,
                    "_pitch",
                    u.plus(
                        u.send(
                            u.class("Math")?,
                            "ceil",
                            &[u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    u.plus(
                                        u.path(row, &["iconContainer", "y"])?,
                                        Number(
                                            (u.number(u.get(
                                                u.class("survarium.player.WeightTipRenderer")?,
                                                "ICON",
                                            )?)) * (u.number(
                                                u.path(row, &["iconContainer", "scaleY"])?,
                                            )),
                                        ),
                                    ),
                                    u.add(&[
                                        u.path(row, &["textFieldLabel", "y"])?,
                                        u.path(row, &["textFieldLabel", "textHeight"])?,
                                        Number(4.0),
                                    ]),
                                ],
                            )?],
                        )?,
                        u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?,
                    ),
                )?;
            }
            y = Number(u.number(u.plus(y, u.get(this, "_pitch")?)));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        {
            let iteration_values = u.get(this, "_valueFields")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                u.set(
                    field,
                    "x",
                    Number(
                        ((u.number(u.send(u.class("Math")?, "ceil", &[w])?)) - (12.0))
                            - (u.number(u.get(field, "textWidth")?)),
                    ),
                )?;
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
        u.set(u.get(this, "_body")?, "x", Number(2.0))?;
        u.set(u.get(this, "_body")?, "y", Number(2.0))?;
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
        if !pieces.missing() {
            u.set(
                pieces,
                "x",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (((u.number(u.path(this, &["_background", "width"])?))
                            - (u.number(u.get(pieces, "width")?)))
                            / (2.0))
                            - (u.number(u.get(u.send(pieces, "getBounds", &[pieces])?, "left")?)),
                    )],
                )?,
            )?;
        }
        {
            let iteration_values = u.get(this, "_sections")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                section_heading = u.at(iteration_values, key_of)?;
                u.set(section_heading, "x", u.path(this, &["_heading", "x"])?)?;
            }
        }
        u.set(this, "_laidOut", Flag(true))?;
        if !(u.truth(u.send(this, "fitGroups", &[])?)) {
            return Ok(Undefined);
        }
        u.set(this, "alpha", Number(1.0))?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "prepare")?,
            ],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "RESIZE")?])?],
        )?;
        Ok(Undefined)
    }

    fn place_heading(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let heading = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));
        u.set(
            heading,
            "y",
            Number(
                (u.number(u.plus(
                    y,
                    u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?,
                ))) - (u.number(u.path(heading, &["textField", "y"])?)),
            ),
        )?;
        Ok(Number(u.number(u.add(&[
            y,
            u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?,
            u.path(heading, &["textField", "textHeight"])?,
            Number(4.0),
            u.get(u.class("survarium.player.WeightTipRenderer")?, "GAP")?,
        ]))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ICON", Number(38.0))?;
        u.set(this, "GAP", Number(3.0))?;
        u.set(this, "VALUE_GAP", Number(16.0))?;
        u.set(
            this,
            "GLYPH",
            u.construct(
                u.class("Rectangle")?,
                &[Number(7.0), Number(9.0), Number(26.0), Number(21.0)],
            )?,
        )?;
        u.set(this, "KILL_WIDTH", Number(39.0))?;
        u.set(
            this,
            "EMBLEM",
            u.construct(
                u.class("Rectangle")?,
                &[Number(4.0), Number(4.0), Number(30.0), Number(30.0)],
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_rows", u.list(&[]))?;
        u.set(this, "_values", u.list(&[]))?;
        u.set(this, "_valueColumn", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "_valueFields", u.list(&[]))?;
        u.set(this, "_sectionSkins", u.list(&[]))?;
        u.set(this, "_sections", u.list(&[]))?;
        u.set(this, "_groups", u.list(&[]))?;
        u.set(this, "_groupHolders", u.list(&[]))?;
        u.set(
            this,
            "_drawn",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.base_init(this, "scaleform.clik.controls.TipRenderer", &[])?;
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
        u.set(this, "alpha", Number(0.0))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "onAdded")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}
