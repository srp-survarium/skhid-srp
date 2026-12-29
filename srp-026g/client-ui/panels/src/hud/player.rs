use super::*;

pub mod kit_panel;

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
