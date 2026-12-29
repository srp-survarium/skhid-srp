use super::*;

pub mod picture {
    use super::*;
    pub const PICTURE: Panel = Panel {
        name: "survarium.Picture",
        base: "Object",
        interfaces: &[],
        shared: &[Method("shown", shown)],
        instance: &[],
        start: None,
        create: None,
    };

    fn shown(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        u.picture(Value::arg(args, 0))
    }
}

pub mod util {
    use super::*;
    pub const UTIL: Panel = Panel {
        name: "survarium.Util",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("equipmentLevel", equipment_level),
            Field("decimalPlaces", Kind::Reference),
            Method("getTimeString", get_time_string),
            Method("getTimeStringMinutes", get_time_string_minutes),
            Method("getTimeStringHours", get_time_string_hours),
            Method("getColor", get_color),
            Method("percent", percent),
            Method("fixed", fixed),
            Method("signed", signed),
            Method("signedPercent", signed_percent),
            Method("styledChar", styled_char),
            Method("escapeHtml", escape_html),
            Method("getIntString", get_int_string),
            Method("getNumberString", get_number_string),
            Method("getHexString", get_hex_string),
            Method("stringToNumber", string_to_number),
            Method("getZeroString", get_zero_string),
            Method("getMoneyString", get_money_string),
            Method("getParentStack", get_parent_stack),
            Method("logObject", log_object),
            Method("traceRelocate", trace_relocate),
            Method("getRomanNumeral", get_roman_numeral),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn equipment_level(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let grade = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if u.compare(grade, Number(6.0), Comparison::LessEqual) {
                Number(1.0)
            } else {
                if u.compare(grade, Number(10.0), Comparison::LessEqual) {
                    Number(2.0)
                } else {
                    Number(3.0)
                }
            },
        ))))
    }

    fn get_time_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let minutes = Number(f64::from(
            u.int(Number(f64::from(u.int(Number((u.number(value)) / (60.0)))))),
        ));
        let seconds = Number(f64::from(u.int(Number((u.number(value)) % (60.0)))));
        let st_min = u.coerce(
            if u.compare(minutes, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(minutes, "toString", &[])?)
            } else {
                u.send(minutes, "toString", &[])?
            },
            Kind::String,
        );
        let st_sec = u.coerce(
            if u.compare(seconds, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(seconds, "toString", &[])?)
            } else {
                u.send(seconds, "toString", &[])?
            },
            Kind::String,
        );
        Ok(u.coerce(u.add(&[st_min, u.text(":"), st_sec]), Kind::String))
    }

    fn get_time_string_minutes(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let hours = Number(f64::from(
            u.int(Number(f64::from(u.int(Number((u.number(value)) / (60.0)))))),
        ));
        let minutes = Number(f64::from(u.int(Number((u.number(value)) % (60.0)))));
        let st_min = u.coerce(
            if u.compare(minutes, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(minutes, "toString", &[])?)
            } else {
                u.send(minutes, "toString", &[])?
            },
            Kind::String,
        );
        let st_hours = u.coerce(
            if u.compare(hours, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(hours, "toString", &[])?)
            } else {
                u.send(hours, "toString", &[])?
            },
            Kind::String,
        );
        Ok(u.coerce(u.add(&[st_hours, u.text(":"), st_min]), Kind::String))
    }

    fn get_time_string_hours(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut hours = Number(f64::from(
            u.int(Number(f64::from(u.int(Number((u.number(value)) / (60.0)))))),
        ));
        hours = Number(f64::from(u.int(Number((u.number(hours)) % (24.0)))));
        let minutes = Number(f64::from(u.int(Number((u.number(value)) % (60.0)))));
        let st_min = u.coerce(
            if u.compare(minutes, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(minutes, "toString", &[])?)
            } else {
                u.send(minutes, "toString", &[])?
            },
            Kind::String,
        );
        let st_hours = u.coerce(
            if u.compare(hours, Number(10.0), Comparison::Less) {
                u.plus(u.text("0"), u.send(hours, "toString", &[])?)
            } else {
                u.send(hours, "toString", &[])?
            },
            Kind::String,
        );
        Ok(u.coerce(u.add(&[st_hours, u.text(":"), st_min]), Kind::String))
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

    fn percent(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let fraction = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number((u.number(fraction)) * (10000.0))],
            )?)) / (100.0),
        ))
    }

    fn fixed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let n = Number(u.number(Value::arg(args, 0)));
        let digits = Number(f64::from(u.int(Value::arg(args, 1))));
        let zeros = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));

        if !(u.truth(u.builtin(Builtin::IsFinite, &[n])?)) {
            return Ok(u.coerce(u.string(n), Kind::String));
        }
        let scale = Number(u.number(u.send(u.class("Math")?, "pow", &[Number(10.0), digits])?));
        let units = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.send(u.class("Math")?, "abs", &[n])?)) * (u.number(scale)),
            )],
        )?));
        let mut fraction = u.coerce(
            u.send(
                Number((u.number(units)) % (u.number(scale))),
                "toString",
                &[],
            )?,
            Kind::String,
        );

        while u.compare(u.get(fraction, "length")?, digits, Comparison::Less) {
            u.iteration()?;
            fraction = u.coerce(u.plus(u.text("0"), fraction), Kind::String);
        }
        if !(u.truth(zeros)) {
            fraction = u.coerce(
                u.send(fraction, "replace", &[u.pattern("0+$", "")?, u.text("")])?,
                Kind::String,
            );
        }
        let text = u.coerce(
            u.plus(
                u.send(
                    u.send(
                        u.class("Math")?,
                        "floor",
                        &[Number((u.number(units)) / (u.number(scale)))],
                    )?,
                    "toString",
                    &[],
                )?,
                if u.compare(u.get(fraction, "length")?, Number(0.0), Comparison::Greater) {
                    u.plus(u.text("."), fraction)
                } else {
                    u.text("")
                },
            ),
            Kind::String,
        );
        Ok(u.coerce(
            u.plus(
                if (u.compare(n, Number(0.0), Comparison::Less)) && (!u.equals(units, Number(0.0)))
                {
                    u.text("-")
                } else {
                    u.text("")
                },
                text,
            ),
            Kind::String,
        ))
    }

    fn signed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let digits = Number(f64::from(u.int(Value::arg(args, 1))));
        let unit = u.coerce(Value::arg(args, 2), Kind::String);

        let text = u.coerce(
            u.send(
                this,
                "fixed",
                &[u.send(u.class("Math")?, "abs", &[value])?, digits],
            )?,
            Kind::String,
        );
        Ok(u.coerce(
            u.plus(
                if u.equals(text, u.text("0")) {
                    u.text("")
                } else {
                    if u.compare(value, Number(0.0), Comparison::Less) {
                        u.text("-")
                    } else {
                        u.text("+")
                    }
                },
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[unit, text],
                )?,
            ),
            Kind::String,
        ))
    }

    fn signed_percent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fraction = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.send(
                this,
                "signed",
                &[
                    Number((u.number(fraction)) * (100.0)),
                    Number(1.0),
                    u.text("st_srp_unit_percent"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn styled_char(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let style = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(u.coerce(
            u.add(&[
                u.text("<"),
                style,
                u.text(">"),
                value,
                u.text("</"),
                style,
                u.text(">"),
            ]),
            Kind::String,
        ))
    }

    fn escape_html(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(u.coerce(
            u.send(
                u.send(
                    u.send(
                        u.send(
                            u.send(
                                u.send(
                                    u.send(
                                        u.send(
                                            u.send(
                                                u.send(u.string(value), "split", &[u.text("&")])?,
                                                "join",
                                                &[u.text("&amp;")],
                                            )?,
                                            "split",
                                            &[u.text("<")],
                                        )?,
                                        "join",
                                        &[u.text("&lt;")],
                                    )?,
                                    "split",
                                    &[u.text(">")],
                                )?,
                                "join",
                                &[u.text("&gt;")],
                            )?,
                            "split",
                            &[u.text("\"")],
                        )?,
                        "join",
                        &[u.text("&quot;")],
                    )?,
                    "split",
                    &[u.text("'")],
                )?,
                "join",
                &[u.text("&apos;")],
            )?,
            Kind::String,
        ))
    }

    fn get_int_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut string: Value;

        let mut number = Number(u.number(value));
        if u.compare(value, Number(10000.0), Comparison::Less) {
            return Ok(u.coerce(u.string(value), Kind::String));
        }
        if u.compare(value, Number(1000000.0), Comparison::Less) {
            string = u.coerce(
                u.send(
                    {
                        number = Number((u.number(number)) / (1000.0));
                        number
                    },
                    "toString",
                    &[],
                )?,
                Kind::String,
            );
        } else {
            string = u.coerce(
                u.send(
                    {
                        number = Number((u.number(number)) / (1000000.0));
                        number
                    },
                    "toString",
                    &[],
                )?,
                Kind::String,
            );
        }
        if (!u.equals(number, Number(f64::from(u.int(number)))))
            && (u.compare(
                u.send(string, "indexOf", &[u.text(".")])?,
                Number(3.0),
                Comparison::Less,
            ))
        {
            string = u.coerce(
                u.send(string, "substr", &[Number(0.0), Number(4.0)])?,
                Kind::String,
            );
        } else {
            string = u.coerce(
                u.send(string, "substr", &[Number(0.0), Number(3.0)])?,
                Kind::String,
            );
        }
        if u.compare(value, Number(1000000.0), Comparison::Less) {
            string = u.coerce(u.plus(string, u.text("k")), Kind::String);
        } else {
            string = u.coerce(u.plus(string, u.text("m")), Kind::String);
        }
        Ok(u.coerce(string, Kind::String))
    }

    fn get_number_string(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let mut string: Value;

        let mut number = Number(u.number(value));
        if u.compare(value, Number(10000.0), Comparison::Less) {
            if u.equals(number, Number(f64::from(u.int(number)))) {
                return Ok(u.coerce(u.string(number), Kind::String));
            } else {
                return Ok(u.coerce(
                    u.send(
                        this,
                        "fixed",
                        &[
                            Number(
                                (f64::from(u.int(Number((u.number(number)) / (0.01))))) / (100.0),
                            ),
                            Number(2.0),
                        ],
                    )?,
                    Kind::String,
                ));
            }
        } else if u.compare(value, Number(1000000.0), Comparison::Less) {
            string = u.coerce(
                u.send(
                    {
                        number = Number((u.number(number)) / (1000.0));
                        number
                    },
                    "toString",
                    &[],
                )?,
                Kind::String,
            );
        } else {
            string = u.coerce(
                u.send(
                    {
                        number = Number((u.number(number)) / (1000000.0));
                        number
                    },
                    "toString",
                    &[],
                )?,
                Kind::String,
            );
        }
        if (!u.equals(number, Number(f64::from(u.int(number)))))
            && (u.compare(
                u.send(string, "indexOf", &[u.text(".")])?,
                Number(3.0),
                Comparison::Less,
            ))
        {
            string = u.coerce(
                u.send(string, "substr", &[Number(0.0), Number(4.0)])?,
                Kind::String,
            );
        } else {
            string = u.coerce(
                u.send(string, "substr", &[Number(0.0), Number(3.0)])?,
                Kind::String,
            );
        }
        if u.compare(value, Number(1000000.0), Comparison::Less) {
            string = u.coerce(u.plus(string, u.text("k")), Kind::String);
        } else {
            string = u.coerce(u.plus(string, u.text("m")), Kind::String);
        }
        Ok(u.coerce(string, Kind::String))
    }

    fn get_hex_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut i: Value;
        let mut v_final_string =
            u.coerce(u.send(value, "toString", &[Number(16.0)])?, Kind::String);
        let v_len = Number(f64::from(u.int(u.get(v_final_string, "length")?) as u32));
        if u.compare(v_len, Number(6.0), Comparison::Less) {
            i = Number(f64::from(u.int(v_len)));

            while u.compare(i, Number(6.0), Comparison::Less) {
                u.iteration()?;
                v_final_string = u.coerce(u.plus(u.text("0"), v_final_string), Kind::String);
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(u.coerce(v_final_string, Kind::String))
    }

    fn string_to_number(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut char_code: Value;
        let mut v_final_string = u.text("");
        let v_len = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, v_len, Comparison::Less) {
            u.iteration()?;
            char_code = Number(f64::from(u.int(u.send(value, "charCodeAt", &[i])?)));
            if ((u.compare(char_code, Number(47.0), Comparison::Greater))
                && (u.compare(char_code, Number(58.0), Comparison::Less)))
                || (u.equals(char_code, Number(46.0)))
            {
                v_final_string = u.coerce(
                    u.plus(v_final_string, u.send(value, "charAt", &[i])?),
                    Kind::String,
                );
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(u.number(v_final_string)))
    }

    fn get_zero_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let length = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2.0))) as u32,
        ));

        let mut i: Value;
        let mut v_final_string = u.coerce(u.send(value, "toString", &[])?, Kind::String);
        let v_len = Number(f64::from(u.int(u.get(v_final_string, "length")?) as u32));
        if u.compare(v_len, length, Comparison::Less) {
            i = Number(f64::from(u.int(v_len)));

            while u.compare(i, length, Comparison::Less) {
                u.iteration()?;
                v_final_string = u.coerce(u.plus(u.text("0"), v_final_string), Kind::String);
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(u.coerce(v_final_string, Kind::String))
    }

    fn get_money_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let mut v_final_string = u.coerce(u.send(value, "toString", &[])?, Kind::String);
        let v_len = Number(f64::from(u.int(u.get(v_final_string, "length")?) as u32));
        let mut i = Number(f64::from(u.int(v_len)));

        while u.compare(i, Number(0.0), Comparison::Greater) {
            u.iteration()?;
            v_final_string = u.coerce(
                u.add(&[
                    u.send(v_final_string, "slice", &[Number(0.0), i])?,
                    u.text(" "),
                    u.send(
                        v_final_string,
                        "slice",
                        &[i, u.get(v_final_string, "length")?],
                    )?,
                ]),
                Kind::String,
            );
            i = Number(f64::from(u.int(Number((u.number(i)) - (3.0)))));
        }
        Ok(u.coerce(v_final_string, Kind::String))
    }

    fn get_parent_stack(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        if !(u.truth(value)) {
            return Ok(u.text("null"));
        }
        let mut target = value;
        let mut stack = u.coerce(u.send(value, "toString", &[])?, Kind::String);

        while u.truth(target) {
            u.iteration()?;
            if (!(u.truth(u.get(target, "parent")?))) || (u.is(target, u.class("Stage")?)) {
                return Ok(u.coerce(stack, Kind::String));
            }
            target = u.get(target, "parent")?;
            stack = u.coerce(
                u.plus(
                    stack,
                    u.add(&[
                        u.text(":"),
                        u.send(target, "toString", &[])?,
                        u.text("|"),
                        u.builtin(Builtin::ClassName, &[target])?,
                    ]),
                ),
                Kind::String,
            );
        }
        Ok(u.coerce(stack, Kind::String))
    }

    fn log_object(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        {
            let iteration_values = value;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                _ = u.coerce(key_of, Kind::String);
            }
        }
        Ok(Undefined)
    }

    fn trace_relocate(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);

        let mut i = Number(0.0);

        while u.compare(i, u.get(items, "length")?, Comparison::Less) {
            u.iteration()?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn get_roman_numeral(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let arabic = u.coerce(u.send(value, "toString", &[])?, Kind::String);
        let mut roman = u.text("");
        let l = Number(f64::from(u.int(u.get(arabic, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            roman = u.coerce(
                u.plus(
                    u.at(
                        u.at(u.get(this, "decimalPlaces")?, i)?,
                        Number(f64::from(u.int(u.send(
                            arabic,
                            "charAt",
                            &[Number(((u.number(l)) - (u.number(i))) - (1.0))],
                        )?))),
                    )?,
                    roman,
                ),
                Kind::String,
            );
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(u.coerce(roman, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "decimalPlaces",
            u.list(&[
                u.list(&[
                    u.text(""),
                    u.text("I"),
                    u.text("II"),
                    u.text("III"),
                    u.text("IV"),
                    u.text("V"),
                    u.text("VI"),
                    u.text("VII"),
                    u.text("VIII"),
                    u.text("IX"),
                ]),
                u.list(&[
                    u.text(""),
                    u.text("X"),
                    u.text("XX"),
                    u.text("XXX"),
                    u.text("XL"),
                    u.text("L"),
                    u.text("LX"),
                    u.text("LXX"),
                    u.text("LXXX"),
                    u.text("XC"),
                ]),
                u.list(&[
                    u.text(""),
                    u.text("C"),
                    u.text("CC"),
                    u.text("CCC"),
                    u.text("CD"),
                    u.text("D"),
                    u.text("DC"),
                    u.text("DCC"),
                    u.text("DCCC"),
                    u.text("CM"),
                ]),
                u.list(&[u.text(""), u.text("M"), u.text("MM"), u.text("MMM")]),
            ]),
        )?;
        Ok(Undefined)
    }
}
