use super::*;

pub mod guesses {
    use super::*;
    pub const GUESSES: Panel = Panel {
        name: "survarium.data.Guesses",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("MOVES", Kind::Int),
            Field("SEND", Kind::Int),
            Field("BUY", Kind::Int),
            Field("SELL", Kind::Int),
            Field("REROLL", Kind::Int),
            Field("CALL", Kind::Int),
            Field("ASK", Kind::Int),
            Field("HOLD", Kind::Int),
            Field("DROP", Kind::Int),
            Field("KIT", Kind::Int),
            Field("INVENTORY", Kind::Int),
            Field("MONEY", Kind::Int),
            Field("ALL", Kind::Int),
            Field("FIRST_GUESSED_ID", Kind::Uint),
            Field("NEW_CONDITION", Kind::Uint),
            Field("_nextId", Kind::Uint),
            Method("guessedId", guessed_id),
            Method("newId", new_id),
            Method("same", same),
            Method("parts", parts),
            Method("names", names),
            Method("rename", rename),
            Method("apply", apply),
            Method("kitAfter", kit_after),
            Method("inventoryAfter", inventory_after),
            Method("moneyAfter", money_after),
            Method("newEntry", new_entry),
            Method("withCount", with_count),
            Method("merged", merged),
            Method("indexOf", index_of),
            Method("field", field),
        ],
        instance: &[
            Field("_latest", Kind::Reference),
            Field("_base", Kind::Reference),
            Field("_made", Kind::Reference),
            Field("_asked", Kind::Reference),
            Field("_named", Kind::Reference),
            Field("_gone", Kind::Reference),
            Method("server", server),
            Method("serverItem", server_item),
            Method("latest", latest),
            Read("waiting", get_waiting),
            Read("made", get_made),
            Method("guess", guess),
            Method("answer", answer),
            Method("adopt", adopt),
            Method("nameBought", name_bought),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn guessed_id(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.compare(
            id,
            u.get(this, "FIRST_GUESSED_ID")?,
            Comparison::GreaterEqual,
        )))
    }

    fn new_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int({
            let prior = u.get(this, "_nextId")?;
            u.set(this, "_nextId", Number((u.number(prior)) + 1.0))?;
            prior
        }) as u32)))
    }

    fn same(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let before = Value::arg(args, 1);
        let mut held: Value;
        let mut was: Value;
        let list: Value;
        let mut i: Value;
        let mut key: Value;
        if value == before {
            return Ok(Flag(true));
        }
        if u.is(value, u.class("Array")?) {
            list = u.cast(before, u.class("Array")?);
            if (list.missing())
                || (!u.equals(
                    u.get(list, "length")?,
                    u.get(u.cast(value, u.class("Array")?), "length")?,
                ))
            {
                return Ok(Flag(false));
            }
            i = Number(0.0);
            while u.compare(i, u.get(list, "length")?, Comparison::Less) {
                u.iteration()?;
                held = u.at(value, i)?;
                was = u.at(list, i)?;
                if (held != was) && (!(u.truth(u.send(this, "same", &[held, was])?))) {
                    return Ok(Flag(false));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            return Ok(Flag(true));
        }
        if (!value.missing()) && (u.equals(u.type_of(value), u.text("object"))) {
            if (before.missing()) || (!u.equals(u.type_of(before), u.text("object"))) {
                return Ok(Flag(false));
            }
            {
                let iteration_values = value;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    key = u.coerce(key_of, Kind::String);
                    held = u.at(value, key)?;
                    was = u.at(before, key)?;
                    if (held != was) && (!(u.truth(u.send(this, "same", &[held, was])?))) {
                        return Ok(Flag(false));
                    }
                }
            }
            return Ok(Flag(true));
        }
        if (u.equals(u.type_of(value), u.text("number")))
            && (u.equals(u.type_of(before), u.text("number")))
        {
            return Ok(Flag(u.truth({
                let test = Flag(u.equals(value, before));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.send(
                            u.class("Math")?,
                            "abs",
                            &[Number((u.number(value)) - (u.number(before)))],
                        )?,
                        Number(
                            (0.000001)
                                * (u.number(u.send(
                                    u.class("Math")?,
                                    "max",
                                    &[Number(1.0), u.send(u.class("Math")?, "abs", &[value])?],
                                )?)),
                        ),
                        Comparison::LessEqual,
                    ))
                }
            })));
        }
        Ok(Flag(value == before))
    }

    fn server(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Value::arg(args, 1);
        u.put(
            u.get(this, "_latest")?,
            u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
            value,
        )?;
        if u.compare(
            u.path(this, &["_asked", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            return Ok(Number(0.0));
        }
        u.put(
            u.get(this, "_base")?,
            u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
            value,
        )?;
        Ok(Number(f64::from(u.int(part))))
    }

    fn server_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let same = Flag(
            u.path(this, &["_base", "inventory"])? == u.path(this, &["_latest", "inventory"])?,
        );
        u.set(
            u.get(this, "_latest")?,
            "inventory",
            u.send(
                u.class("survarium.data.Guesses")?,
                "merged",
                &[u.path(this, &["_latest", "inventory"])?, value],
            )?,
        )?;
        u.set(
            u.get(this, "_base")?,
            "inventory",
            if u.truth(same) {
                u.path(this, &["_latest", "inventory"])?
            } else {
                u.send(
                    u.class("survarium.data.Guesses")?,
                    "merged",
                    &[u.path(this, &["_base", "inventory"])?, value],
                )?
            },
        )?;
        Ok(Undefined)
    }

    fn latest(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        u.at(
            u.get(this, "_latest")?,
            u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
        )
    }

    fn get_waiting(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_asked", "length"])?),
        )))
    }

    fn get_made(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_made", "length"])?),
        )))
    }

    fn guess_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.equals(u.at(u.get(outer, "gone")?, id)?, Flag(true))))
    }

    fn guess_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth(u.send(
            u.class("survarium.data.Guesses")?,
            "guessedId",
            &[id],
        )?)))
    }

    fn guess(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("gone", Null)]);
        let made = Value::arg(args, 0);

        u.send(
            u.class("survarium.data.Guesses")?,
            "rename",
            &[made, u.get(this, "_named")?],
        )?;
        u.set(scope, "gone", u.get(this, "_gone")?)?;
        let ids = u.send(u.class("survarium.data.Guesses")?, "names", &[made])?;
        if u.truth(u.send(ids, "some", &[u.bind(scope, guess_callback)])?) {
            return Ok(Number(f64::from(
                u.int(u.get(u.class("survarium.data.Guesses")?, "DROP")?),
            )));
        }
        if u.truth(u.send(ids, "some", &[u.bind(scope, guess_callback_2)])?) {
            u.send(u.get(this, "_made")?, "push", &[made])?;
            return Ok(Number(f64::from(
                u.int(u.get(u.class("survarium.data.Guesses")?, "HOLD")?),
            )));
        }
        if !u.equals(
            u.get(made, "kind")?,
            u.get(u.class("survarium.data.Guesses")?, "CALL")?,
        ) {
            u.send(u.get(this, "_made")?, "push", &[made])?;
            u.send(u.get(this, "_asked")?, "push", &[made])?;
        }
        Ok(Number(f64::from(
            u.int(u.get(u.class("survarium.data.Guesses")?, "ASK")?),
        )))
    }

    fn parts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        {
            let case_value = u.get(made, "kind")?;
            let choice = if case_value == u.get(this, "MOVES")? {
                0
            } else if case_value == u.get(this, "BUY")? {
                1
            } else if case_value == u.get(this, "REROLL")? {
                2
            } else if case_value == u.get(this, "SELL")? {
                3
            } else {
                4
            };
            if choice == 0 {
                return Ok(Number(f64::from(u.int(u.get(this, "KIT")?))));
            }
            if choice <= 1 {
                return Ok(Number(f64::from(u.int(Number(f64::from(
                    u.int(Number(f64::from(
                        u.int(u.get(this, "INVENTORY")?) | u.int(u.get(this, "MONEY")?),
                    ))) | u.int(if u.equals(u.get(made, "slot")?, Number(100.0)) {
                        Number(0.0)
                    } else {
                        u.get(this, "KIT")?
                    }),
                ))))));
            }
            if choice <= 2 {
                return Ok(Number(f64::from(u.int(
                    if u.truth(u.get(made, "donor")?) {
                        Number(f64::from(
                            u.int(Number(f64::from(
                                u.int(u.get(this, "MONEY")?) | u.int(u.get(this, "INVENTORY")?),
                            ))) | u.int(u.get(this, "KIT")?),
                        ))
                    } else {
                        u.get(this, "MONEY")?
                    },
                ))));
            }
            if choice <= 3 {
                return Ok(Number(f64::from(u.int(Number(f64::from(
                    u.int(Number(f64::from(
                        u.int(u.get(this, "INVENTORY")?) | u.int(u.get(this, "MONEY")?),
                    ))) | u.int(if u.equals(u.get(made, "units")?, Number(0.0)) {
                        u.get(this, "KIT")?
                    } else {
                        Number(0.0)
                    }),
                ))))));
            }
            if choice <= 4 {
                return Ok(Number(0.0));
            }
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let answer = Number(f64::from(u.int(Value::arg(args, 0))));

        let adopted: Value;

        let mut made: Value;
        let mut id: Value;

        let mut redraw = Number(0.0);

        let released = u.list(&[]);
        let dropped = u.list(&[]);
        if !u.equals(answer, Number(1.0)) {
            {
                let iteration_values = u.get(this, "_made")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    made = u.at(iteration_values, key_of)?;
                    redraw = Number(f64::from(u.int(Number(f64::from(
                        u.int(redraw)
                            | u.int(u.send(
                                u.class("survarium.data.Guesses")?,
                                "parts",
                                &[made],
                            )?),
                    )))));
                    if u.equals(
                        u.get(made, "kind")?,
                        u.get(u.class("survarium.data.Guesses")?, "BUY")?,
                    ) {
                        {
                            let iteration_values = u.get(made, "ids")?;
                            for key_of in u.keys(iteration_values)? {
                                u.iteration()?;
                                id = Number(f64::from(
                                    u.int(u.at(iteration_values, key_of)?) as u32
                                ));
                                u.put(u.get(this, "_gone")?, id, Flag(true))?;
                            }
                        }
                    } else if u.equals(
                        u.send(u.get(this, "_asked")?, "indexOf", &[made])?,
                        Number(-1.0),
                    ) {
                        u.send(dropped, "push", &[made])?;
                    }
                }
            }
            u.set(u.get(this, "_made")?, "length", Number(0.0))?;
            u.set(u.get(this, "_asked")?, "length", Number(0.0))?;
            adopted = Number(f64::from(u.int(u.send(this, "adopt", &[])?)));
            return Ok(u.record(&[
                ("redraw", Number(f64::from(u.int(redraw) | u.int(adopted)))),
                ("adopted", adopted),
                ("released", released),
                ("dropped", dropped),
            ]));
        }
        let answered = u.send(u.get(this, "_asked")?, "shift", &[])?;
        if answered.missing() {
            return Ok(u.record(&[
                ("redraw", Number(0.0)),
                ("adopted", Number(0.0)),
                ("released", released),
                ("dropped", dropped),
            ]));
        }
        u.send(
            u.get(this, "_made")?,
            "splice",
            &[
                u.send(u.get(this, "_made")?, "indexOf", &[answered])?,
                Number(1.0),
            ],
        )?;
        let before = u.path(this, &["_base", "inventory"])?;
        adopted = Number(f64::from(u.int(u.send(this, "adopt", &[])?)));
        redraw = Number(f64::from(u.int(Number(f64::from(
            u.int(u.send(u.class("survarium.data.Guesses")?, "parts", &[answered])?)
                | u.int(adopted),
        )))));
        if u.equals(
            u.get(answered, "kind")?,
            u.get(u.class("survarium.data.Guesses")?, "BUY")?,
        ) {
            redraw = Number(f64::from(u.int(Number(f64::from(
                u.int(redraw)
                    | u.int(u.send(
                        this,
                        "nameBought",
                        &[
                            answered,
                            if before.missing() {
                                u.list(&[])
                            } else {
                                before
                            },
                            if u.path(this, &["_base", "inventory"])?.missing() {
                                u.list(&[])
                            } else {
                                u.path(this, &["_base", "inventory"])?
                            },
                            released,
                            dropped,
                        ],
                    )?),
            )))));
        }
        Ok(u.record(&[
            ("redraw", redraw),
            ("adopted", adopted),
            ("released", released),
            ("dropped", dropped),
            ("rollItem", u.get(answered, "rollItem")?),
        ]))
    }

    fn adopt(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut part: Value;
        let mut changed = Number(0.0);
        {
            let iteration_values = u.list(&[
                u.get(u.class("survarium.data.Guesses")?, "KIT")?,
                u.get(u.class("survarium.data.Guesses")?, "INVENTORY")?,
                u.get(u.class("survarium.data.Guesses")?, "MONEY")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if u.at(
                    u.get(this, "_base")?,
                    u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
                )? != u.at(
                    u.get(this, "_latest")?,
                    u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
                )? {
                    u.put(
                        u.get(this, "_base")?,
                        u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
                        u.at(
                            u.get(this, "_latest")?,
                            u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
                        )?,
                    )?;
                    changed = Number(f64::from(
                        u.int(Number(f64::from(u.int(changed) | u.int(part)))),
                    ));
                }
            }
        }
        Ok(Number(f64::from(u.int(changed))))
    }

    fn name_bought_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.equals(u.at(u.get(outer, "gone")?, id)?, Flag(true))))
    }

    fn name_bought_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth(u.send(
            u.class("survarium.data.Guesses")?,
            "guessedId",
            &[id],
        )?)))
    }

    fn name_bought(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("gone", Null)]);
        let bought = Value::arg(args, 0);
        let before = Value::arg(args, 1);
        let after = Value::arg(args, 2);
        let released = Value::arg(args, 3);
        let dropped = Value::arg(args, 4);

        let mut old: Value;

        let mut entry: Value;

        let mut made: Value;
        let known = u.record(&[]);
        {
            let iteration_values = before;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                old = u.at(iteration_values, key_of)?;
                u.put(
                    known,
                    Number(f64::from(u.int(u.get(old, "id")?) as u32)),
                    Flag(true),
                )?;
            }
        }
        let found = u.list(&[]);
        {
            let iteration_values = after;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                if (u.equals(
                    Number(f64::from(u.int(u.get(entry, "dictId")?) as u32)),
                    Number(f64::from(u.int(u.get(bought, "dictId")?) as u32)),
                )) && ((u.compare(u.get(bought, "units")?, Number(0.0), Comparison::Greater))
                    || (!(u.truth(
                        u.at(known, Number(f64::from(u.int(u.get(entry, "id")?) as u32)))?,
                    ))))
                {
                    u.send(
                        found,
                        "push",
                        &[Number(f64::from(u.int(u.get(entry, "id")?) as u32))],
                    )?;
                }
            }
        }
        u.send(found, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        let named = u.get(this, "_named")?;
        u.set(scope, "gone", u.get(this, "_gone")?)?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(bought, &["ids", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.compare(i, u.get(found, "length")?, Comparison::Less) {
                u.put(named, u.at(u.get(bought, "ids")?, i)?, u.at(found, i)?)?;
            } else {
                u.put(
                    u.get(scope, "gone")?,
                    u.at(u.get(bought, "ids")?, i)?,
                    Flag(true),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let mut redraw = Number(0.0);
        let mut at = Number(0.0);
        while u.compare(at, u.path(this, &["_made", "length"])?, Comparison::Less) {
            u.iteration()?;
            made = u.at(u.get(this, "_made")?, at)?;
            if !u.equals(
                u.send(u.get(this, "_asked")?, "indexOf", &[made])?,
                Number(-1.0),
            ) {
                at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
                continue;
            }
            if u.truth(u.send(
                u.send(u.class("survarium.data.Guesses")?, "names", &[made])?,
                "some",
                &[u.bind(scope, name_bought_callback)],
            )?) {
                u.send(u.get(this, "_made")?, "splice", &[at, Number(1.0)])?;
                redraw = Number(f64::from(u.int(Number(f64::from(
                    u.int(redraw)
                        | u.int(u.send(u.class("survarium.data.Guesses")?, "parts", &[made])?),
                )))));
                u.send(dropped, "push", &[made])?;
                continue;
            }
            u.send(u.class("survarium.data.Guesses")?, "rename", &[made, named])?;
            if u.truth(u.send(
                u.send(u.class("survarium.data.Guesses")?, "names", &[made])?,
                "some",
                &[u.bind(scope, name_bought_callback_2)],
            )?) {
                at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
                continue;
            }
            u.send(released, "push", &[made])?;
            if u.equals(
                u.get(made, "kind")?,
                u.get(u.class("survarium.data.Guesses")?, "CALL")?,
            ) {
                u.send(u.get(this, "_made")?, "splice", &[at, Number(1.0)])?;
                continue;
            }
            u.send(u.get(this, "_asked")?, "push", &[made])?;
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(redraw))))
    }

    fn names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);

        let mut move_: Value;
        let mut at: Value;
        let ids = u.list(&[]);
        if (u.equals(u.get(made, "kind")?, u.get(this, "MOVES")?))
            || (u.equals(u.get(made, "kind")?, u.get(this, "SEND")?))
        {
            {
                let iteration_values = u.get(made, "moves")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    move_ = u.at(iteration_values, key_of)?;
                    u.send(
                        ids,
                        "push",
                        &[Number(f64::from(u.int(u.get(move_, "id")?) as u32))],
                    )?;
                }
            }
        } else if u.equals(u.get(made, "kind")?, u.get(this, "SELL")?) {
            u.send(
                ids,
                "push",
                &[Number(f64::from(u.int(u.get(made, "id")?) as u32))],
            )?;
        } else if u.equals(u.get(made, "kind")?, u.get(this, "REROLL")?) {
            u.send(
                ids,
                "push",
                &[
                    Number(f64::from(u.int(u.get(made, "rollItem")?) as u32)),
                    Number(f64::from(u.int(u.get(made, "donor")?) as u32)),
                ],
            )?;
        } else if u.equals(u.get(made, "kind")?, u.get(this, "CALL")?) {
            {
                let iteration_values = u.get(made, "at")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    at = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                    u.send(
                        ids,
                        "push",
                        &[Number(f64::from(
                            u.int(u.at(u.get(made, "args")?, at)?) as u32
                        ))],
                    )?;
                }
            }
        }
        Ok(ids)
    }

    fn rename(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let made = Value::arg(args, 0);
        let named = Value::arg(args, 1);
        let mut move_: Value;
        let mut at: Value;
        if (u.equals(u.get(made, "kind")?, u.get(this, "MOVES")?))
            || (u.equals(u.get(made, "kind")?, u.get(this, "SEND")?))
        {
            {
                let iteration_values = u.get(made, "moves")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    move_ = u.at(iteration_values, key_of)?;
                    if !u
                        .at(named, Number(f64::from(u.int(u.get(move_, "id")?) as u32)))?
                        .missing()
                    {
                        u.set(
                            move_,
                            "id",
                            u.at(named, Number(f64::from(u.int(u.get(move_, "id")?) as u32)))?,
                        )?;
                    }
                }
            }
        } else if (u.equals(u.get(made, "kind")?, u.get(this, "SELL")?))
            && (!u
                .at(named, Number(f64::from(u.int(u.get(made, "id")?) as u32)))?
                .missing())
        {
            u.set(
                made,
                "id",
                u.at(named, Number(f64::from(u.int(u.get(made, "id")?) as u32)))?,
            )?;
        } else if u.equals(u.get(made, "kind")?, u.get(this, "REROLL")?) {
            if !u
                .at(
                    named,
                    Number(f64::from(u.int(u.get(made, "rollItem")?) as u32)),
                )?
                .missing()
            {
                u.set(
                    made,
                    "rollItem",
                    u.at(
                        named,
                        Number(f64::from(u.int(u.get(made, "rollItem")?) as u32)),
                    )?,
                )?;
            }
            if !u
                .at(
                    named,
                    Number(f64::from(u.int(u.get(made, "donor")?) as u32)),
                )?
                .missing()
            {
                u.set(
                    made,
                    "donor",
                    u.at(
                        named,
                        Number(f64::from(u.int(u.get(made, "donor")?) as u32)),
                    )?,
                )?;
            }
        } else if u.equals(u.get(made, "kind")?, u.get(this, "CALL")?) {
            {
                let iteration_values = u.get(made, "at")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    at = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                    if !u
                        .at(
                            named,
                            Number(f64::from(u.int(u.at(u.get(made, "args")?, at)?) as u32)),
                        )?
                        .missing()
                    {
                        u.put(
                            u.get(made, "args")?,
                            at,
                            u.at(
                                named,
                                Number(f64::from(u.int(u.at(u.get(made, "args")?, at)?) as u32)),
                            )?,
                        )?;
                    }
                }
            }
        }
        Ok(Undefined)
    }

    fn shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut made: Value;
        let mut value = u.at(
            u.get(this, "_base")?,
            u.send(u.class("survarium.data.Guesses")?, "field", &[part])?,
        )?;
        if value.missing() {
            return Ok(value);
        }
        {
            let iteration_values = u.get(this, "_made")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                made = u.at(iteration_values, key_of)?;
                value = u.send(
                    u.class("survarium.data.Guesses")?,
                    "apply",
                    &[part, value, made],
                )?;
            }
        }
        Ok(value)
    }

    fn apply(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Value::arg(args, 1);
        let made = Value::arg(args, 2);
        if u.equals(part, u.get(this, "KIT")?) {
            return u.send(this, "kitAfter", &[value, made]);
        }
        if u.equals(part, u.get(this, "INVENTORY")?) {
            return u.send(
                this,
                "inventoryAfter",
                &[u.cast(value, u.class("Array")?), made],
            );
        }
        u.send(
            this,
            "moneyAfter",
            &[Number(f64::from(u.int(value) as u32)), made],
        )
    }

    fn kit_after(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut kit = Value::arg(args, 0);
        let made = Value::arg(args, 1);
        let mut moves = Null;
        let mut move_: Value;
        let mut placed: Value;
        if u.equals(u.get(made, "kind")?, u.get(this, "MOVES")?) {
            moves = u.get(made, "moves")?;
        } else if (u.equals(u.get(made, "kind")?, u.get(this, "BUY")?))
            && (!u.equals(u.get(made, "slot")?, Number(100.0)))
        {
            moves = u.list(&[u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    u.get(made, "kit")?,
                    u.at(u.get(made, "ids")?, Number(0.0))?,
                    u.get(made, "dictId")?,
                    Number(100.0),
                    u.get(made, "slot")?,
                    Number(1.0),
                ],
            )?]);
        } else if (u.equals(u.get(made, "kind")?, u.get(this, "REROLL")?))
            && (u.truth(u.get(made, "donor")?))
        {
            moves = u.list(&[u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    u.get(kit, "profileId")?,
                    u.get(made, "donor")?,
                    Number(0.0),
                    Number(100.0),
                    Number(100.0),
                    Number(1.0),
                ],
            )?]);
        } else if (u.equals(u.get(made, "kind")?, u.get(this, "SELL")?))
            && (u.equals(u.get(made, "units")?, Number(0.0)))
        {
            moves = u.list(&[u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    u.get(kit, "profileId")?,
                    u.get(made, "id")?,
                    Number(0.0),
                    Number(100.0),
                    Number(100.0),
                    Number(1.0),
                ],
            )?]);
        }
        {
            let iteration_values = moves;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                move_ = u.at(iteration_values, key_of)?;
                placed = u.send(
                    u.class("survarium.data.Relocation")?,
                    "placed",
                    &[kit, move_],
                )?;
                if !placed.missing() {
                    kit = placed;
                }
            }
        }
        Ok(kit)
    }

    fn inventory_after(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        let made = Value::arg(args, 1);
        let after: Value;
        let entry: Value;
        let mut at: Value;
        let mut id: Value;
        if u.equals(u.get(made, "kind")?, u.get(this, "BUY")?) {
            after = u.send(items, "concat", &[])?;
            if u.compare(u.get(made, "units")?, Number(0.0), Comparison::Greater) {
                at = Number(f64::from(u.int(u.send(
                    this,
                    "indexOf",
                    &[
                        after,
                        u.text("dictId"),
                        Number(f64::from(u.int(u.get(made, "dictId")?) as u32)),
                    ],
                )?)));
                if !u.equals(at, Number(-1.0)) {
                    u.put(
                        after,
                        at,
                        u.send(
                            this,
                            "withCount",
                            &[
                                u.at(after, at)?,
                                u.plus(
                                    Number(f64::from(
                                        u.int(u.get(u.at(after, at)?, "condition_or_stack")?)
                                            as u32,
                                    )),
                                    Number(f64::from(u.int(u.get(made, "units")?) as u32)),
                                ),
                            ],
                        )?,
                    )?;
                    return Ok(after);
                }
                u.send(
                    after,
                    "push",
                    &[u.send(
                        this,
                        "newEntry",
                        &[
                            u.at(u.get(made, "ids")?, Number(0.0))?,
                            u.get(made, "dictId")?,
                            u.get(made, "seller")?,
                            u.get(made, "units")?,
                        ],
                    )?],
                )?;
                return Ok(after);
            }
            {
                let iteration_values = u.get(made, "ids")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    id = Number(f64::from(u.int(u.at(iteration_values, key_of)?) as u32));
                    u.send(
                        after,
                        "push",
                        &[u.send(
                            this,
                            "newEntry",
                            &[
                                id,
                                u.get(made, "dictId")?,
                                u.get(made, "seller")?,
                                u.get(this, "NEW_CONDITION")?,
                            ],
                        )?],
                    )?;
                }
            }
            return Ok(after);
        }
        if (u.equals(u.get(made, "kind")?, u.get(this, "REROLL")?))
            && (u.truth(u.get(made, "donor")?))
        {
            after = u.send(items, "concat", &[])?;
            at = Number(f64::from(u.int(u.send(
                this,
                "indexOf",
                &[after, u.text("id"), u.get(made, "donor")?],
            )?)));
            if u.compare(at, Number(0.0), Comparison::GreaterEqual) {
                u.send(after, "splice", &[at, Number(1.0)])?;
            }
            at = Number(f64::from(u.int(u.send(
                this,
                "indexOf",
                &[after, u.text("id"), u.get(made, "rollItem")?],
            )?)));
            if u.compare(at, Number(0.0), Comparison::GreaterEqual) {
                entry = u.send(
                    this,
                    "withCount",
                    &[
                        u.at(after, at)?,
                        u.get(u.at(after, at)?, "condition_or_stack")?,
                    ],
                )?;
                u.set(
                    entry,
                    "modifiers",
                    if u.truth(u.get(entry, "modifiers")?) {
                        u.send(
                            u.get(entry, "modifiers")?,
                            "concat",
                            &[u.list(&[u.get(made, "modifier")?])],
                        )?
                    } else {
                        u.list(&[u.get(made, "modifier")?])
                    },
                )?;
                u.set(
                    entry,
                    "rarity_level",
                    u.plus(
                        Number(f64::from(u.int(u.get(entry, "rarity_level")?) as u32)),
                        Number(1.0),
                    ),
                )?;
                u.put(after, at, entry)?;
            }
            return Ok(after);
        }
        if u.equals(u.get(made, "kind")?, u.get(this, "SELL")?) {
            at = Number(f64::from(u.int(u.send(
                this,
                "indexOf",
                &[
                    items,
                    u.text("id"),
                    Number(f64::from(u.int(u.get(made, "id")?) as u32)),
                ],
            )?)));
            if u.equals(at, Number(-1.0)) {
                return Ok(items);
            }
            after = u.send(items, "concat", &[])?;
            entry = u.at(after, at)?;
            if (u.compare(u.get(made, "units")?, Number(0.0), Comparison::Greater))
                && (u.compare(
                    Number(f64::from(u.int(u.get(entry, "condition_or_stack")?) as u32)),
                    Number(f64::from(u.int(u.get(made, "units")?) as u32)),
                    Comparison::Greater,
                ))
            {
                u.put(
                    after,
                    at,
                    u.send(
                        this,
                        "withCount",
                        &[
                            entry,
                            Number(
                                (f64::from(u.int(u.get(entry, "condition_or_stack")?) as u32))
                                    - (f64::from(u.int(u.get(made, "units")?) as u32)),
                            ),
                        ],
                    )?,
                )?;
            } else {
                u.send(after, "splice", &[at, Number(1.0)])?;
            }
            return Ok(after);
        }
        Ok(items)
    }

    fn money_after(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let money = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let made = Value::arg(args, 1);
        if (u.equals(u.get(made, "kind")?, u.get(this, "BUY")?))
            || (u.equals(u.get(made, "kind")?, u.get(this, "REROLL")?))
        {
            return Ok(Number(f64::from(u.int(
                if u.compare(
                    money,
                    Number(f64::from(u.int(u.get(made, "cost")?) as u32)),
                    Comparison::Greater,
                ) {
                    Number((u.number(money)) - (f64::from(u.int(u.get(made, "cost")?) as u32)))
                } else {
                    Number(0.0)
                },
            ) as u32)));
        }
        if u.equals(u.get(made, "kind")?, u.get(this, "SELL")?) {
            return Ok(Number(f64::from(
                u.int(u.plus(money, Number(f64::from(u.int(u.get(made, "pay")?) as u32)))) as u32,
            )));
        }
        Ok(Number(f64::from(u.int(money) as u32)))
    }

    fn new_entry(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let seller = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let count = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        Ok(u.record(&[
            ("id", id),
            ("dictId", dict_id),
            ("faction_id", seller),
            ("condition_or_stack", count),
            ("repair_time", Number(0.0)),
            ("reroll_time", Number(0.0)),
            ("is_attached_to", Number(0.0)),
            ("upgrades", u.list(&[])),
            ("modifiers", u.list(&[])),
            ("rarity_level", Number(0.0)),
        ]))
    }

    fn with_count(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let entry = Value::arg(args, 0);
        let count = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut key: Value;
        let copy = u.record(&[]);
        {
            let iteration_values = entry;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(copy, key, u.at(entry, key)?)?;
            }
        }
        u.set(copy, "condition_or_stack", count)?;
        Ok(copy)
    }

    fn merged(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        let value = Value::arg(args, 1);

        let mut key: Value;

        if items.missing() {
            return Ok(items);
        }
        let at = Number(f64::from(u.int(u.send(
            this,
            "indexOf",
            &[
                items,
                u.text("id"),
                Number(f64::from(u.int(u.get(value, "id")?) as u32)),
            ],
        )?)));
        if u.equals(at, Number(-1.0)) {
            return u.send(items, "concat", &[u.list(&[value])]);
        }
        let copy = u.record(&[]);
        {
            let iteration_values = u.at(items, at)?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(copy, key, u.at(u.at(items, at)?, key)?)?;
            }
        }
        {
            let iteration_values = value;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(copy, key, u.at(value, key)?)?;
            }
        }
        let after = u.send(items, "concat", &[])?;
        u.put(after, at, copy)?;
        Ok(after)
    }

    fn index_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        let field = u.coerce(Value::arg(args, 1), Kind::String);
        let value = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let mut i = Number(0.0);
        while u.compare(i, u.get(items, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                Number(f64::from(u.int(u.at(u.at(items, i)?, field)?) as u32)),
                value,
            ) {
                return Ok(Number(f64::from(u.int(i))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            if u.equals(part, u.get(this, "KIT")?) {
                u.text("kit")
            } else {
                if u.equals(part, u.get(this, "INVENTORY")?) {
                    u.text("inventory")
                } else {
                    u.text("money")
                }
            },
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MOVES", Number(1.0))?;
        u.set(this, "SEND", Number(2.0))?;
        u.set(this, "BUY", Number(3.0))?;
        u.set(this, "SELL", Number(4.0))?;
        u.set(this, "REROLL", Number(5.0))?;
        u.set(this, "CALL", Number(6.0))?;
        u.set(this, "HOLD", Number(1.0))?;
        u.set(this, "DROP", Number(2.0))?;
        u.set(this, "KIT", Number(1.0))?;
        u.set(this, "INVENTORY", Number(2.0))?;
        u.set(this, "MONEY", Number(4.0))?;
        u.set(
            this,
            "ALL",
            Number(f64::from(
                u.int(Number(f64::from(
                    u.int(u.get(this, "KIT")?) | u.int(u.get(this, "INVENTORY")?),
                ))) | u.int(u.get(this, "MONEY")?),
            )),
        )?;
        u.set(this, "FIRST_GUESSED_ID", Number(1879048192.0))?;
        u.set(this, "NEW_CONDITION", Number(100.0))?;
        u.set(this, "_nextId", u.get(this, "FIRST_GUESSED_ID")?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_latest",
            u.record(&[("kit", Null), ("inventory", Null), ("money", Null)]),
        )?;
        u.set(
            this,
            "_base",
            u.record(&[("kit", Null), ("inventory", Null), ("money", Null)]),
        )?;
        u.set(this, "_made", u.list(&[]))?;
        u.set(this, "_asked", u.list(&[]))?;
        u.set(this, "_named", u.record(&[]))?;
        u.set(this, "_gone", u.record(&[]))?;
        u.base_init(this, "Object", &[])?;
        Ok(Undefined)
    }
}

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
            Field("_sheet", Kind::Reference),
            Field("_iconW", Kind::Uint),
            Field("_iconH", Kind::Uint),
            Field("_stepH", Kind::Uint),
            Field("_stepV", Kind::Uint),
            Field("_vertical", Kind::Boolean),
            Field("_atStart", Kind::Boolean),
            Field("_inset", Kind::Uint),
            Field("_count", Kind::Uint),
            Method("getIcon", get_icon),
            Method("iconData", icon_data),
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

        let bmp = u.construct(
            u.class("Bitmap")?,
            &[
                u.send(this, "iconData", &[icon_id])?,
                u.get(u.class("PixelSnapping")?, "ALWAYS")?,
            ],
        )?;
        u.set(bmp, "smoothing", Flag(true))?;
        let icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
        u.send(icon, "loadImage", &[bmp])?;
        Ok(icon)
    }

    fn icon_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let column: Value;
        let row: Value;
        let offset: Value;
        if u.compare(icon_id, u.get(this, "_count")?, Comparison::GreaterEqual) {
            return Ok(Null);
        }
        let mut icon = u.at(u.get(this, "_icons")?, icon_id)?;
        if icon.missing() {
            column = Number(f64::from(u.int(if u.truth(u.get(this, "_vertical")?) {
                Number(f64::from(u.int(Number(
                    (u.number(icon_id)) / (u.number(u.get(this, "rows")?)),
                )) as u32))
            } else {
                Number((u.number(icon_id)) % (u.number(u.get(this, "columns")?)))
            }) as u32));
            row = Number(f64::from(u.int(if u.truth(u.get(this, "_vertical")?) {
                Number((u.number(icon_id)) % (u.number(u.get(this, "rows")?)))
            } else {
                Number(f64::from(u.int(Number(
                    (u.number(icon_id)) / (u.number(u.get(this, "columns")?)),
                )) as u32))
            }) as u32));
            offset = u.construct(u.class("Matrix")?, &[])?;
            u.send(
                offset,
                "translate",
                &[
                    Number(
                        ((-(u.number(u.plus(u.get(this, "_iconW")?, u.get(this, "_stepH")?))))
                            * (u.number(column)))
                            - (u.number(if u.truth(u.get(this, "_atStart")?) {
                                u.get(this, "_stepH")?
                            } else {
                                Number(0.0)
                            })),
                    ),
                    Number(
                        (((-(u.number(u.plus(u.get(this, "_iconH")?, u.get(this, "_stepV")?))))
                            * (u.number(row)))
                            - (u.number(if u.truth(u.get(this, "_atStart")?) {
                                u.get(this, "_stepV")?
                            } else {
                                Number(0.0)
                            })))
                            - (u.number(u.get(this, "_inset")?)),
                    ),
                ],
            )?;
            icon = u.construct(
                u.class("BitmapData")?,
                &[
                    u.get(this, "_iconW")?,
                    u.get(this, "_iconH")?,
                    Flag(true),
                    Number(0.0),
                ],
            )?;
            u.send(
                icon,
                "draw",
                &[
                    u.get(this, "_sheet")?,
                    offset,
                    Null,
                    Null,
                    u.construct(
                        u.class("Rectangle")?,
                        &[
                            Number(0.0),
                            Number(0.0),
                            u.get(this, "_iconW")?,
                            u.get(this, "_iconH")?,
                        ],
                    )?,
                ],
            )?;
            u.put(u.get(this, "_icons")?, icon_id, icon)?;
        }
        Ok(icon)
    }

    fn to_string(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.text("[IconContainer]"))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ids", u.construct(u.class("Dictionary")?, &[])?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let icon_w = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let icon_h = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let sheet = Value::arg(args, 3);
        let vertical = Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false))));
        let count = Number(f64::from(
            u.int(args.get(5).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let step_h = Number(f64::from(
            u.int(args.get(6).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let step_v = Number(f64::from(
            u.int(args.get(7).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let at_start = Flag(u.truth(args.get(8).copied().unwrap_or(Flag(true))));
        let inset = Number(f64::from(
            u.int(args.get(9).copied().unwrap_or(Number(0.0))) as u32,
        ));
        u.set(this, "_icons", u.construct(u.class("Array")?, &[])?)?;
        u.base_init(this, "Object", &[])?;
        u.put(
            u.get(u.class("survarium.data.IconContainer")?, "_ids")?,
            name,
            this,
        )?;
        u.set(this, "_sheet", sheet)?;
        u.set(this, "_iconW", icon_w)?;
        u.set(this, "_iconH", icon_h)?;
        u.set(this, "_stepH", step_h)?;
        u.set(this, "_stepV", step_v)?;
        u.set(this, "_vertical", vertical)?;
        u.set(this, "_atStart", at_start)?;
        u.set(this, "_inset", inset)?;
        u.set(
            this,
            "columns",
            u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.get(sheet, "width")?)) / (u.number(u.plus(icon_w, step_h))),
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
                    (u.number(u.get(sheet, "height")?)) / (u.number(u.plus(icon_h, step_v))),
                )],
            )?,
        )?;
        u.set(
            this,
            "_count",
            if u.truth(count) {
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        count,
                        Number(
                            (u.number(u.get(this, "rows")?)) * (u.number(u.get(this, "columns")?)),
                        ),
                    ],
                )?
            } else {
                Number((u.number(u.get(this, "rows")?)) * (u.number(u.get(this, "columns")?)))
            },
        )?;
        Ok(Undefined)
    }
}

pub mod item_data {
    use super::*;
    pub const ITEM_DATA: Panel = Panel {
        name: "survarium.data.ItemData",
        base: "Object",
        interfaces: &[],
        shared: &[Field("_stamps", Kind::Uint)],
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
            Field("price", Kind::Uint),
            Field("itemLevel", Kind::Uint),
            Read("equipmentLevel", get_equipment_level),
            Field("matchMakingLevel", Kind::Uint),
            Field("clipSize", Kind::Uint),
            Field("itemSize", Kind::Number),
            Field("quickSlotItemSize", Kind::Number),
            Field("requiredBags", Kind::Number),
            Field("clipsInBag", Kind::Number),
            Field("sellerLevel", Kind::Uint),
            Field("slotId", Kind::Uint),
            Field("slotTarget", Kind::Uint),
            Field("weaponTarget", Kind::Uint),
            Field("index", Kind::Uint),
            Field("type", Kind::Uint),
            Field("weight", Kind::Number),
            Field("rank", Kind::Uint),
            Field("camoAvailable", Kind::Uint),
            Field("decalAvailable", Kind::Uint),
            Field("upgradesAvailable", Kind::Uint),
            Field("modifierUpgraded", Kind::Uint),
            Field("dragEnabled", Kind::Boolean),
            Field("isWeapon", Kind::Boolean),
            Field("showed", Kind::Boolean),
            Field("isNew", Kind::Boolean),
            Field("enabled", Kind::Boolean),
            Field("isStack", Kind::Boolean),
            Field("oneHanded", Kind::Boolean),
            Field("buyable", Kind::Boolean),
            Field("buyValue", Kind::Boolean),
            Field("canBuy", Kind::Boolean),
            Field("equipped", Kind::Boolean),
            Field("fromBundle", Kind::Boolean),
            Field("name", Kind::String),
            Field("stockName", Kind::String),
            Field("itemDescription", Kind::String),
            Field("modifiersDescription", Kind::String),
            Field("tipText", Kind::String),
            Field("lockText", Kind::String),
            Field("unlockLevelLabel", Kind::String),
            Field("modifiers", Kind::Reference),
            Field("modifiersDefault", Kind::Reference),
            Field("parts", Kind::Reference),
            Field("properties", Kind::Reference),
            Field("sellers", Kind::Reference),
            Field("ammoText", Kind::String),
            Field("_upgrades", Kind::Reference),
            Field("camoItem", Kind::Int),
            Field("decalItem", Kind::Reference),
            Field("additionalSlots", Kind::Reference),
            Field("reticle", Kind::Reference),
            Field("secondSightItem", Kind::Uint),
            Field("content", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("dragIcon", Kind::Reference),
            Field("messIcon", Kind::Reference),
            Field("sellerIcon", Kind::Reference),
            Field("stamp", Kind::Uint),
            Method("restamp", restamp),
            Write("upgrades", set_upgrades),
            Read("upgrades", get_upgrades),
            Read("hasUpgrades", get_has_upgrades),
            Method("clone", clone),
        ],
        start: None,
        create: Some(build),
    };

    fn get_equipment_level(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "superCategory")?, Number(4.0)) {
            return Ok(Number(0.0));
        }
        Ok(Number(f64::from(u.int(u.send(
            u.class("survarium.Util")?,
            "equipmentLevel",
            &[u.get(this, "itemLevel")?],
        )?) as u32)))
    }

    fn restamp(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "stamp", {
            let target_obj = u.class("survarium.data.ItemData")?;
            u.set(
                target_obj,
                "_stamps",
                Number((u.number(u.get(target_obj, "_stamps")?)) + 1.0),
            )?
        })?;
        Ok(Undefined)
    }

    fn set_upgrades(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_upgrades", value)?;
        Ok(Undefined)
    }

    fn get_upgrades(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_upgrades")
    }

    fn get_has_upgrades(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "parts")?.missing());
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!u.get(this, "_upgrades")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.path(this, &["_upgrades", "length"])?,
                            Number(0.0),
                            Comparison::Greater,
                        ))
                    }
                }
            }
        })))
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
        u.set(item_data, "stamp", u.get(origin, "stamp")?)?;
        u.set(item_data, "name", u.get(origin, "name")?)?;
        u.set(item_data, "decalItem", u.get(origin, "decalItem")?)?;
        u.set(item_data, "stockName", u.get(origin, "stockName")?)?;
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
        u.set(item_data, "showed", u.get(origin, "showed")?)?;
        u.set(item_data, "isNew", u.get(origin, "isNew")?)?;
        u.set(item_data, "enabled", u.get(origin, "enabled")?)?;
        u.set(item_data, "isStack", u.get(origin, "isStack")?)?;
        u.set(item_data, "oneHanded", u.get(origin, "oneHanded")?)?;
        u.set(item_data, "buyable", u.get(origin, "buyable")?)?;
        u.set(item_data, "buyValue", u.get(origin, "buyValue")?)?;
        u.set(item_data, "canBuy", u.get(origin, "canBuy")?)?;
        u.set(item_data, "equipped", u.get(origin, "equipped")?)?;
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
        u.set(item_data, "parts", u.get(origin, "parts")?)?;
        u.set(item_data, "properties", u.get(origin, "properties")?)?;
        u.set(item_data, "sellers", u.get(origin, "sellers")?)?;
        u.set(item_data, "equipped", u.get(origin, "equipped")?)?;
        u.set(item_data, "fromBundle", u.get(origin, "fromBundle")?)?;
        u.set(
            item_data,
            "additionalSlots",
            u.get(origin, "additionalSlots")?,
        )?;
        u.set(item_data, "reticle", u.get(origin, "reticle")?)?;
        u.set(
            item_data,
            "secondSightItem",
            u.get(origin, "secondSightItem")?,
        )?;
        Ok(item_data)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "itemSize", Number(0.0))?;
        u.set(this, "quickSlotItemSize", Number(0.0))?;
        u.set(this, "requiredBags", Number(0.0))?;
        u.set(this, "clipsInBag", Number(0.0))?;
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
            Method("categoryOf", category_of),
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

    fn category_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(
            if (u.truth(u.get(this, "_itemDescriptors")?))
                && (!u.at(u.get(this, "_itemDescriptors")?, dict_id)?.missing())
            {
                Number(f64::from(u.int(u.get(
                    u.at(u.get(this, "_itemDescriptors")?, dict_id)?,
                    "category",
                )?)))
            } else {
                Number(-1.0)
            },
        ))))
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
            Method("descriptions", descriptions),
            Method("knows", knows),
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

    fn descriptions(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut description: Value;
        let all = u.list(&[]);
        {
            let iteration_values = u.get(this, "_propertyDescriptors")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                description = u.at(iteration_values, key_of)?;
                u.send(all, "push", &[description])?;
            }
        }
        Ok(all)
    }

    fn knows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_propertyDescriptors")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(
                    !u.at(u.get(this, "_propertyDescriptors")?, prop_id)?
                        .missing(),
                )
            }
        })))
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

pub mod relocation {
    use super::*;
    pub const RELOCATION: Panel = Panel {
        name: "survarium.data.Relocation",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("move", move_),
            Method("placed", placed),
            Method("signature", signature),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn move_(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let profile = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let source_slot = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let target_slot = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        let count = Number(f64::from(u.int(Value::arg(args, 5)) as u32));
        Ok(u.record(&[
            ("profile", profile),
            ("id", id),
            ("dict_id", dict_id),
            ("sourceSlot", source_slot),
            ("targetSlot", target_slot),
            ("count", count),
        ]))
    }

    fn placed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);
        let move_ = Value::arg(args, 1);

        let mut item: Value;

        let mut key: Value;
        if (kit.missing())
            || (!u.equals(
                Number(f64::from(u.int(u.get(move_, "profile")?) as u32)),
                Number(f64::from(u.int(u.get(kit, "profileId")?) as u32)),
            ))
        {
            return Ok(Null);
        }
        let source = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(move_, "sourceSlot")?) as u32))) as u32,
        ));
        let target = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(move_, "targetSlot")?) as u32))) as u32,
        ));
        if (u.compare(source, Number(100.0), Comparison::Greater))
            || (u.compare(target, Number(100.0), Comparison::Greater))
        {
            return Ok(Null);
        }
        let id = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(move_, "id")?) as u32))) as u32,
        ));
        let items = u.list(&[]);
        {
            let iteration_values = u.get(kit, "items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                if (!u.equals(Number(f64::from(u.int(u.get(item, "itemId")?) as u32)), id))
                    && ((u.equals(target, Number(100.0)))
                        || (!u.equals(
                            Number(f64::from(u.int(u.get(item, "slotId")?) as u32)),
                            target,
                        )))
                {
                    u.send(items, "push", &[item])?;
                }
            }
        }
        if !u.equals(target, Number(100.0)) {
            u.send(
                items,
                "push",
                &[u.record(&[
                    ("itemId", id),
                    ("slotId", target),
                    ("condition_or_stack", Number(1.0)),
                ])],
            )?;
        }
        let copy = u.record(&[]);
        {
            let iteration_values = kit;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(copy, key, u.at(kit, key)?)?;
            }
        }
        u.set(copy, "items", items)?;
        Ok(copy)
    }

    fn signature(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kit = Value::arg(args, 0);

        let mut item: Value;
        if kit.missing() {
            return Ok(u.text(""));
        }
        let worn = u.list(&[]);
        {
            let iteration_values = u.get(kit, "items")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                item = u.at(iteration_values, key_of)?;
                u.send(
                    worn,
                    "push",
                    &[u.add(&[
                        Number(f64::from(u.int(u.get(item, "itemId")?) as u32)),
                        u.text("@"),
                        Number(f64::from(u.int(u.get(item, "slotId")?) as u32)),
                    ])],
                )?;
            }
        }
        u.send(worn, "sort", &[])?;
        Ok(u.coerce(
            u.add(&[
                Number(f64::from(u.int(u.get(kit, "profileId")?) as u32)),
                u.text(":"),
                u.send(worn, "join", &[u.text(",")])?,
            ]),
            Kind::String,
        ))
    }
}
