use super::*;

pub mod clan_window {
    use super::*;
    pub const CLAN_WINDOW: Panel = Panel {
        name: "survarium.clan.ClanWindow",
        base: "survarium.controls.UIWindow",
        interfaces: &[],
        shared: &[
            Field("_state", Kind::Uint),
            Field("_clanMembers", Kind::Reference),
            Method("isInClan", is_in_clan),
            Method("getMembersList", get_members_list),
            Method("getState", get_state),
        ],
        instance: &[
            Field("createClanRenderer", Kind::Reference),
            Field("manageClanRenderer", Kind::Reference),
            Field("wheels", Kind::Reference),
            Field("lockBackground", Kind::Reference),
            Read("height", get_height),
            Read("width", get_width),
            Method("onActivate", on_activate),
            Method("setPlayerData", set_player_data),
            Method("setClanName", set_clan_name),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn is_in_clan(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn get_members_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let members: Value;
        let count: Value;
        let mut self_skipped: Value;
        let mut i: Value;
        if u.truth(u.get(this, "_clanMembers")?) {
            members = u.list(&[]);
            count = Number(f64::from(
                u.int(u.path(this, &["_clanMembers", "length"])?) as u32
            ));
            self_skipped = Flag(false);
            i = Number(0.0);

            while u.compare(i, count, Comparison::Less) {
                u.iteration()?;
                if (u.truth(self_skipped))
                    || (!u.equals(
                        u.get(u.at(u.get(this, "_clanMembers")?, i)?, "name")?,
                        u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?,
                    ))
                {
                    u.send(members, "push", &[u.at(u.get(this, "_clanMembers")?, i)?])?;
                } else {
                    self_skipped = Flag(true);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            return Ok(members);
        }
        Ok(u.list(&[]))
    }

    fn get_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_state")?) as u32)))
    }

    fn get_height(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(902.0))
    }

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(580.0))
    }

    fn on_activate(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["lockBackground", "visible"])?) {
            u.send(u.get(this, "wheels")?, "playAnimation", &[Flag(true)])?;
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("clan_window_opened")],
        )?;
        Ok(Undefined)
    }

    fn set_player_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        if u.truth(u.path(this, &["createClanRenderer", "visible"])?) {
            u.send(
                u.get(this, "createClanRenderer")?,
                "setPlayerData",
                &[players],
            )?;
        } else {
            u.set(
                u.class("survarium.clan.ClanWindow")?,
                "_clanMembers",
                players,
            )?;
            u.send(
                u.get(this, "manageClanRenderer")?,
                "setPlayerData",
                &[players],
            )?;
        }
        Ok(Undefined)
    }

    fn set_clan_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clan_name = u.coerce(Value::arg(args, 0), Kind::String);
        let abbreviation = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(
            u.path(this, &["manageClanRenderer", "textFieldClan"])?,
            "text",
            u.add(&[clan_name, u.text(" ["), abbreviation, u.text("]")]),
        )?;
        u.set(
            u.path(this, &["manageClanRenderer", "textFieldLabel"])?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("clan")],
                )?,
                u.text(" ["),
                abbreviation,
                u.text("]"),
            ]),
        )?;
        u.send(
            u.get(this, "createClanRenderer")?,
            "setClanName",
            &[clan_name, abbreviation],
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(
            u.class("survarium.controls.PlayerInfo")?,
            "isClanManager",
            Flag(u.equals(state, Number(1.0))),
        )?;
        if u.truth(u.path(this, &["lockBackground", "visible"])?) {
            u.set(u.get(this, "lockBackground")?, "visible", Flag(false))?;
            u.set(u.get(this, "wheels")?, "visible", Flag(false))?;
            u.send(u.get(this, "wheels")?, "playAnimation", &[Flag(false)])?;
        }
        u.set(u.class("survarium.clan.ClanWindow")?, "_state", state)?;
        if u.compare(
            u.get(u.class("survarium.clan.ClanWindow")?, "_state")?,
            Number(3.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "manageClanRenderer")?, "visible", Flag(false))?;
            u.set(u.get(this, "createClanRenderer")?, "visible", Flag(true))?;
            u.send(
                u.get(this, "createClanRenderer")?,
                "setState",
                &[u.get(u.class("survarium.clan.ClanWindow")?, "_state")?],
            )?;
        } else {
            u.set(u.get(this, "manageClanRenderer")?, "visible", Flag(true))?;
            u.set(u.get(this, "createClanRenderer")?, "visible", Flag(false))?;
            u.send(
                u.get(this, "manageClanRenderer")?,
                "setState",
                &[u.get(u.class("survarium.clan.ClanWindow")?, "_state")?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UIWindow", &[])?;
        u.set(u.get(this, "manageClanRenderer")?, "visible", Flag(false))?;
        u.set(u.get(this, "createClanRenderer")?, "visible", Flag(true))?;
        u.send(
            u.get(this, "createClanRenderer")?,
            "setState",
            &[u.get(u.class("survarium.clan.ClanWindow")?, "_state")?],
        )?;
        Ok(Undefined)
    }
}

pub mod create_clan_window {
    use super::*;
    pub const CREATE_CLAN_WINDOW: Panel = Panel {
        name: "survarium.clan.CreateClanWindow",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldClanName", Kind::Reference),
            Field("textFieldAbbreviation", Kind::Reference),
            Field("textFieldAbbreviationInfo", Kind::Reference),
            Field("textFieldRegister", Kind::Reference),
            Field("textFieldCostValue", Kind::Reference),
            Field("textFieldInfo1", Kind::Reference),
            Field("textFieldInfo2", Kind::Reference),
            Field("textFieldStatus", Kind::Reference),
            Field("textFieldPaid", Kind::Reference),
            Field("textFieldBrackets2", Kind::Reference),
            Field("textFieldBrackets", Kind::Reference),
            Field("textInputClanName", Kind::Reference),
            Field("textInputClanAbbreviation", Kind::Reference),
            Field("btnPayRegistration", Kind::Reference),
            Field("btnAccept", Kind::Reference),
            Field("btnInvitePlayer", Kind::Reference),
            Field("btnLeave", Kind::Reference),
            Field("btnReserveClanName", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("moneyIcon", Kind::Reference),
            Field("lockArea", Kind::Reference),
            Field("warningContainer", Kind::Reference),
            Field("warningContainerAbb", Kind::Reference),
            Field("loadingIndicator", Kind::Reference),
            Field("loadingIndicatorAbb", Kind::Reference),
            Field("moneyIcon2", Kind::Reference),
            Field("payRegistrationStepper", Kind::Reference),
            Field("clanInvitesList", Kind::Reference),
            Field("searchComponent", Kind::Reference),
            Field("_playersRequired", Kind::Uint),
            Field("_lastClanName", Kind::String),
            Field("_lastClanAbbreviation", Kind::String),
            Field("_state", Kind::Uint),
            Field("_clanCost", Kind::Uint),
            Field("_registrationMoneyProgress", Kind::Uint),
            Field("_frames", Kind::Int),
            Write("totalPlayers", set_total_players),
            Write("clanPlayers", set_clan_players),
            Write("registrationPaid", set_registration_paid),
            Method("setState", set_state),
            Method("updateClanCreationEnabled", update_clan_creation_enabled),
            Method(
                "setClanCreationCostProgress",
                set_clan_creation_cost_progress,
            ),
            Method("setClanCreationCost", set_clan_creation_cost),
            Method("setPlayerData", set_player_data),
            Method("setClanName", set_clan_name),
            Method("setClanPlayersRequired", set_clan_players_required),
            Method(
                "handleClanAbbreviationValidation",
                handle_clan_abbreviation_validation,
            ),
            Method("handleClanNameValidation", handle_clan_name_validation),
            Method("configUI", config_ui),
            Method("onNicknameChange", on_nickname_change),
            Method("onTextUpdate", on_text_update),
            Method("onTextInputFocusOut", on_text_input_focus_out),
            Method("inputNamePress", input_name_press),
            Method("onRednerAfterFocus", on_redner_after_focus),
            Method("onTextInputFocus", on_text_input_focus),
            Method("changeInputName", change_input_name),
            Method("cancelClanRegistration", cancel_clan_registration),
            Method("updateRegistrationStepper", update_registration_stepper),
            Method("leaveClan", leave_clan),
            Method("reserveClanName", reserve_clan_name),
            Method("onBuyRegistration", on_buy_registration),
            Method(
                "requestAbbreviationValidation",
                request_abbreviation_validation,
            ),
            Method("updateBrackets", update_brackets),
            Method("requestNameValidation", request_name_validation),
            Method("onInvitePlayerClicked", on_invite_player_clicked),
            Method("onRegisterClanClicked", on_register_clan_clicked),
            Method("onLocalization", on_localization),
        ],
        start: None,
        create: Some(build),
    };

    fn set_total_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_playersRequired", value)?;
        Ok(Undefined)
    }

    fn set_clan_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(
            u.get(this, "textFieldStatus")?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("clan_players_ready")],
                )?,
                u.send(value, "toString", &[])?,
                u.text("/"),
                u.send(u.get(this, "_playersRequired")?, "toString", &[])?,
            ]),
        )?;
        Ok(Undefined)
    }

    fn set_registration_paid(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "textFieldPaid")?, "visible", value)?;
        u.send(this, "updateClanCreationEnabled", &[])?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_state", state)?;
        if u.compare(u.get(this, "_state")?, Number(3.0), Comparison::Less) {
            if !u.equals(u.get(this, "currentFrame")?, Number(1.0)) {
                u.send(this, "gotoAndStop", &[Number(1.0)])?;
            }
        } else if !u.equals(u.get(this, "currentFrame")?, Number(2.0)) {
            u.send(this, "gotoAndStop", &[Number(2.0)])?;
        }
        u.set(
            u.get(this, "btnAccept")?,
            "visible",
            u.set(
                u.get(this, "btnCancel")?,
                "visible",
                Flag(!u.equals(u.get(this, "_state")?, Number(2.0))),
            )?,
        )?;
        u.set(
            u.get(this, "btnLeave")?,
            "visible",
            Flag(u.equals(u.get(this, "_state")?, Number(2.0))),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "enabled",
            u.set(
                u.path(this, &["searchComponent", "textInput"])?,
                "enabled",
                Flag(u.equals(u.get(this, "_state")?, Number(1.0))),
            )?,
        )?;
        if !(u.truth(u.path(this, &["btnCancel", "enabled"])?)) {
            u.set(u.get(this, "btnInvitePlayer")?, "enabled", Flag(false))?;
        }
        u.set(
            u.get(this, "textInputClanName")?,
            "enabled",
            u.set(
                u.get(this, "textInputClanAbbreviation")?,
                "enabled",
                Flag(u.equals(u.get(this, "_state")?, Number(0.0))),
            )?,
        )?;
        u.set(
            u.get(this, "clanInvitesList")?,
            "enabled",
            Flag(u.equals(u.get(this, "_state")?, Number(1.0))),
        )?;
        u.set(
            u.get(this, "textInputClanName")?,
            "alpha",
            u.set(
                u.get(this, "textInputClanAbbreviation")?,
                "alpha",
                if u.equals(u.get(this, "_state")?, Number(0.0)) {
                    Number(1.0)
                } else {
                    Number(0.7)
                },
            )?,
        )?;
        u.set(
            u.get(this, "clanInvitesList")?,
            "alpha",
            if u.truth(u.path(this, &["clanInvitesList", "enabled"])?) {
                Number(1.0)
            } else {
                Number(0.5)
            },
        )?;
        u.set(u.get(this, "btnReserveClanName")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "moneyIcon2")?,
            "visible",
            u.set(
                u.get(this, "payRegistrationStepper")?,
                "visible",
                u.set(
                    u.get(this, "btnPayRegistration")?,
                    "visible",
                    u.set(
                        u.get(this, "textFieldCostValue")?,
                        "visible",
                        u.set(
                            u.get(this, "moneyIcon")?,
                            "visible",
                            u.set(
                                u.get(this, "textFieldRegister")?,
                                "visible",
                                Flag(!u.equals(u.get(this, "_state")?, Number(0.0))),
                            )?,
                        )?,
                    )?,
                )?,
            )?,
        )?;
        u.set(
            u.get(this, "btnReserveClanName")?,
            "visible",
            Flag(u.equals(u.get(this, "_state")?, Number(0.0))),
        )?;
        if u.equals(u.get(this, "_state")?, Number(0.0)) {
            u.set(u.get(this, "lockArea")?, "visible", Flag(true))?;
            u.set(u.get(this, "lockArea")?, "y", Number(233.0))?;
            u.set(
                u.get(this, "lockArea")?,
                "height",
                Number(
                    ((u.number(u.get(this, "height")?))
                        - (u.number(u.path(this, &["lockArea", "y"])?)))
                        - (82.0),
                ),
            )?;
        } else {
            u.set(u.get(this, "lockArea")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn update_clan_creation_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "enabled",
            Flag(u.compare(
                u.get(this, "_registrationMoneyProgress")?,
                u.get(this, "_clanCost")?,
                Comparison::Less,
            )),
        )?;
        u.set(u.get(this, "textFieldPaid")?, "text", u.text(""))?;
        u.set(u.get(this, "btnPayRegistration")?, "enabled", {
            let test = Flag(!(u.truth(u.path(this, &["textFieldPaid", "visible"])?)));
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["payRegistrationStepper", "enabled"])?
            }
        })?;
        u.set(
            u.get(this, "btnPayRegistration")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[if u.truth(u.path(this, &["textFieldPaid", "visible"])?) {
                    u.text("clan_registration_paid")
                } else {
                    u.text("clan_buy_registration_button_label")
                }],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldCostValue")?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.set(
            u.get(this, "textFieldCostValue")?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[
                        u.send(u.get(this, "_registrationMoneyProgress")?, "toString", &[])?,
                        u.text("highlight"),
                    ],
                )?,
                u.text(" / "),
                u.send(u.get(this, "_clanCost")?, "toString", &[])?,
            ]),
        )?;
        u.set(
            u.get(this, "moneyIcon")?,
            "x",
            Number(
                (((u.number(u.plus(
                    u.path(this, &["textFieldCostValue", "x"])?,
                    u.path(this, &["textFieldCostValue", "width"])?,
                ))) - (u.number(u.path(this, &["textFieldCostValue", "textWidth"])?)))
                    - (u.number(u.path(this, &["moneyIcon", "width"])?)))
                    - (5.0),
            ),
        )?;
        u.set(
            u.get(this, "textFieldRegister")?,
            "width",
            Number((u.number(u.path(this, &["moneyIcon", "x"])?)) - (20.0)),
        )?;
        u.set(
            u.get(this, "textFieldRegister")?,
            "x",
            Number(
                ((u.number(u.path(this, &["moneyIcon", "x"])?))
                    - (u.number(u.path(this, &["textFieldRegister", "width"])?)))
                    - (u.number(u.path(this, &["moneyIcon", "width"])?)),
            ),
        )?;
        u.send(this, "updateRegistrationStepper", &[])?;
        Ok(Undefined)
    }

    fn set_clan_creation_cost_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let progress = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_registrationMoneyProgress", progress)?;
        u.send(this, "updateClanCreationEnabled", &[])?;
        Ok(Undefined)
    }

    fn set_clan_creation_cost(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cost = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_clanCost", cost)?;
        u.send(this, "updateClanCreationEnabled", &[])?;
        Ok(Undefined)
    }

    fn set_player_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        u.set(
            u.get(this, "clanInvitesList")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[players])?,
        )?;
        Ok(Undefined)
    }

    fn set_clan_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clan_name = u.coerce(Value::arg(args, 0), Kind::String);
        let abbreviation = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(u.get(this, "textInputClanName")?, "text", clan_name)?;
        u.set(
            u.get(this, "textInputClanAbbreviation")?,
            "text",
            abbreviation,
        )?;
        u.send(
            u.get(this, "textInputClanAbbreviation")?,
            "validateNow",
            &[],
        )?;
        u.send(this, "updateBrackets", &[])?;
        Ok(Undefined)
    }

    fn set_clan_players_required(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let count = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_playersRequired", count)?;
        Ok(Undefined)
    }

    fn handle_clan_abbreviation_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_valid = Flag(u.truth(Value::arg(args, 0)));
        let abbreviation = u.coerce(Value::arg(args, 1), Kind::String);
        let error_text = u.coerce(args.get(2).copied().unwrap_or(Null), Kind::String);
        if !u.equals(u.get(this, "_lastClanAbbreviation")?, abbreviation) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "loadingIndicatorAbb")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        if u.equals(is_valid, Flag(false)) {
            u.set(
                u.path(this, &["warningContainerAbb", "textField"])?,
                "text",
                error_text,
            )?;
            u.set(u.get(this, "warningContainerAbb")?, "visible", Flag(true))?;
            if u.equals(
                u.path(this, &["warningContainerAbb", "currentFrame"])?,
                Number(1.0),
            ) {
                u.send(
                    u.get(this, "warningContainerAbb")?,
                    "gotoAndPlay",
                    &[Number(2.0)],
                )?;
            } else if u.compare(
                u.path(this, &["warningContainerAbb", "currentFrame"])?,
                Number(10.0),
                Comparison::Greater,
            ) {
                u.send(
                    u.get(this, "warningContainerAbb")?,
                    "gotoAndPlay",
                    &[Number(10.0)],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn handle_clan_name_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_valid = Flag(u.truth(Value::arg(args, 0)));
        let clan_name = u.coerce(Value::arg(args, 1), Kind::String);
        let error_text = u.coerce(args.get(2).copied().unwrap_or(Null), Kind::String);
        if !u.equals(u.get(this, "_lastClanName")?, clan_name) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        if u.equals(is_valid, Flag(false)) {
            u.set(
                u.path(this, &["warningContainer", "textField"])?,
                "text",
                error_text,
            )?;
            u.set(u.get(this, "warningContainer")?, "visible", Flag(true))?;
            if u.equals(
                u.path(this, &["warningContainer", "currentFrame"])?,
                Number(1.0),
            ) {
                u.send(
                    u.get(this, "warningContainer")?,
                    "gotoAndPlay",
                    &[Number(2.0)],
                )?;
            } else if u.compare(
                u.path(this, &["warningContainer", "currentFrame"])?,
                Number(10.0),
                Comparison::Greater,
            ) {
                u.send(
                    u.get(this, "warningContainer")?,
                    "gotoAndPlay",
                    &[Number(10.0)],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(u.get(this, "btnInvitePlayer")?, "enabled", Flag(false))?;
        u.send(
            u.path(this, &["searchComponent", "playersList"])?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "changeInputName")?],
        )?;
        u.send(
            u.get(this, "searchComponent")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onTextInputFocus")?,
            ],
        )?;
        u.send(
            u.get(this, "searchComponent")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextInputFocusOut")?,
            ],
        )?;
        u.send(
            u.path(this, &["searchComponent", "textInput"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onNicknameChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["searchComponent", "textInput"])?,
            "addEventListener",
            &[u.text("stateChange"), u.get(this, "onNicknameChange")?],
        )?;
        u.set(
            u.get(this, "textFieldBrackets2")?,
            "mouseEnabled",
            u.set(
                u.get(this, "textFieldBrackets")?,
                "mouseEnabled",
                Flag(false),
            )?,
        )?;
        u.set(
            u.get(this, "textFieldBrackets2")?,
            "visible",
            u.set(u.get(this, "textFieldBrackets")?, "visible", Flag(false))?,
        )?;
        {
            let target_obj = u.get(this, "textFieldBrackets")?;
            u.set(
                target_obj,
                "x",
                u.plus(u.get(target_obj, "x")?, Number(3.0)),
            )?
        };
        {
            let target_obj = u.get(this, "textFieldBrackets2")?;
            u.set(
                target_obj,
                "y",
                Number((u.number(u.get(target_obj, "y")?)) - (1.0)),
            )?
        };
        {
            let target_obj = u.get(this, "textFieldBrackets")?;
            u.set(
                target_obj,
                "y",
                Number((u.number(u.get(target_obj, "y")?)) - (1.0)),
            )?
        };
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocalization")?, u.text("clan_window_label")],
        )?;
        u.send(
            u.get(this, "btnPayRegistration")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onBuyRegistration")?],
        )?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRegisterClanClicked")?],
        )?;
        u.send(
            u.get(this, "btnInvitePlayer")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onInvitePlayerClicked")?],
        )?;
        u.send(
            u.path(this, &["textInputClanName", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "requestNameValidation")?,
            ],
        )?;
        u.send(
            u.path(this, &["textInputClanAbbreviation", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "requestAbbreviationValidation")?,
            ],
        )?;
        u.send(
            u.get(this, "textInputClanAbbreviation")?,
            "addEventListener",
            &[u.text("resetText"), u.get(this, "onTextUpdate")?],
        )?;
        u.set(
            u.get(this, "warningContainerAbb")?,
            "visible",
            u.set(u.get(this, "warningContainer")?, "visible", Flag(false))?,
        )?;
        u.send(this, "setClanCreationCost", &[Number(0.0)])?;
        u.set(this, "clanPlayers", Number(0.0))?;
        u.set(u.get(this, "textFieldPaid")?, "visible", Flag(false))?;
        u.set(u.get(this, "btnPayRegistration")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(
            u.get(this, "loadingIndicatorAbb")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(
            u.get(this, "btnReserveClanName")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "reserveClanName")?],
        )?;
        u.send(
            u.get(this, "btnLeave")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "leaveClan")?],
        )?;
        u.send(
            u.get(this, "btnCancel")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "cancelClanRegistration")?,
            ],
        )?;
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "editable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "minimum",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "maximum",
            Number(1000.0),
        )?;
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "stepSize",
            Number(1000.0),
        )?;
        u.set(u.get(this, "payRegistrationStepper")?, "value", Number(0.0))?;
        u.send(this, "updateRegistrationStepper", &[])?;
        Ok(Undefined)
    }

    fn on_nickname_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "btnInvitePlayer")?, "enabled", {
            let test = Flag(!u.equals(
                u.path(this, &["searchComponent", "textInput", "text"])?,
                u.text(""),
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.path(this, &["searchComponent", "textInput", "text"])?,
                    u.path(this, &["searchComponent", "textInput", "defaultText"])?,
                ))
            }
        })?;
        Ok(Undefined)
    }

    fn on_text_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateBrackets", &[])?;
        Ok(Undefined)
    }

    fn on_text_input_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_frames", Number(0.0))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "onRednerAfterFocus")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn input_name_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "onRednerAfterFocus")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_redner_after_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_frames",
            Number((u.number(u.get(this, "_frames")?)) + 1.0),
        )?;
        if (u.compare(u.get(this, "_frames")?, Number(20.0), Comparison::Less))
            && (!(u.truth(u.path(this, &["stage", "focus"])?)))
        {
            return Ok(Undefined);
        }
        u.set(this, "_frames", Number(0.0))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "onRednerAfterFocus")?,
            ],
        )?;
        if (u.truth(u.send(
            u.class("survarium.controls.SrvContextMenu")?,
            "getInstance",
            &[],
        )?)) && (u.truth(u.get(
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?,
            "parent",
        )?)) {
            return Ok(Undefined);
        }
        if (u.truth(u.path(this, &["stage", "focus"])?))
            && (u.truth(u.send(
                u.get(this, "searchComponent")?,
                "contains",
                &[u.path(this, &["stage", "focus"])?],
            )?))
        {
            return Ok(Undefined);
        }
        u.send(u.get(this, "searchComponent")?, "cleanUp", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn on_text_input_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);
        u.send(
            u.get(this, "searchComponent")?,
            "setFriendsList",
            &[u.send(
                u.class("survarium.friends.FriendsMenu")?,
                "getFriendsList",
                &[],
            )?],
        )?;
        Ok(Undefined)
    }

    fn change_input_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let player: Value;
        if (!(u.truth(event)))
            || ((u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)))
        {
            return Ok(Undefined);
        }
        let selected_item = u.get(event, "itemData")?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "onRednerAfterFocus")?,
            ],
        )?;
        u.send(
            u.get(this, "searchComponent")?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextInputFocusOut")?,
            ],
        )?;
        u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
        if u.truth(selected_item) {
            player = selected_item;
            u.set(
                u.path(this, &["searchComponent", "textInput"])?,
                "text",
                u.get(player, "name")?,
            )?;
            u.set(u.get(this, "btnInvitePlayer")?, "enabled", Flag(true))?;
        }
        u.send(
            u.get(this, "searchComponent")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextInputFocusOut")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn cancel_clan_registration(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("cancel_clan_registration")],
        )?;
        Ok(Undefined)
    }

    fn update_registration_stepper(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let max_payment = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(
                    (u.number(u.get(this, "_clanCost")?))
                        - (u.number(u.get(this, "_registrationMoneyProgress")?)),
                ),
                u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
            ],
        )?)));
        u.set(
            u.get(this, "payRegistrationStepper")?,
            "maximum",
            max_payment,
        )?;
        Ok(Undefined)
    }

    fn leave_clan(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("leave_clan")],
        )?;
        Ok(Undefined)
    }

    fn reserve_clan_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("reserve_clan_name"),
                u.path(this, &["textInputClanName", "text"])?,
                u.path(this, &["textInputClanAbbreviation", "text"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_buy_registration(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let amount = Number(f64::from(
            u.int(u.path(this, &["payRegistrationStepper", "value"])?) as u32,
        ));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("buy_clan_registration"), amount],
        )?;
        Ok(Undefined)
    }

    fn request_abbreviation_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_lastClanAbbreviation",
            u.path(this, &["textInputClanAbbreviation", "textField", "text"])?,
        )?;
        u.send(this, "updateBrackets", &[])?;
        u.send(
            u.get(this, "loadingIndicatorAbb")?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "btnReserveClanName")?, "enabled", Flag(false))?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("request_clan_abbreviation_validation"),
                u.get(this, "_lastClanAbbreviation")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn update_brackets(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let abbreviation = u.coerce(
            u.path(this, &["textInputClanAbbreviation", "textField", "text"])?,
            Kind::String,
        );
        u.set(
            u.get(this, "textFieldBrackets2")?,
            "x",
            u.add(&[
                u.path(this, &["textInputClanAbbreviation", "x"])?,
                u.path(
                    this,
                    &["textInputClanAbbreviation", "textField", "textWidth"],
                )?,
                Number(12.0),
            ]),
        )?;
        u.set(
            u.get(this, "textFieldBrackets2")?,
            "visible",
            u.set(u.get(this, "textFieldBrackets")?, "visible", {
                let test = Flag(!u.equals(abbreviation, u.text("")));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(
                        abbreviation,
                        u.path(this, &["textInputClanAbbreviation", "defaultText"])?,
                    ))
                }
            })?,
        )?;
        Ok(Undefined)
    }

    fn request_name_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_lastClanName",
            u.path(this, &["textInputClanName", "textField", "text"])?,
        )?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "btnReserveClanName")?, "enabled", Flag(false))?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("request_clan_name_validation"),
                u.get(this, "_lastClanName")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_invite_player_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("invite_player_to_clan"),
                u.path(this, &["searchComponent", "textInput", "text"])?,
            ],
        )?;
        u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
        u.set(u.get(this, "btnInvitePlayer")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn on_register_clan_clicked(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("create_clan")],
        )?;
        Ok(Undefined)
    }

    fn on_localization(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(args.first().copied().unwrap_or(Null), Kind::String);
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_cancel_button_label")],
            )?,
        )?;
        u.set(
            u.get(this, "btnLeave")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_leave_button_label")],
            )?,
        )?;
        u.set(
            u.get(this, "btnReserveClanName")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_reserve_name_button_label")],
            )?,
        )?;
        u.set(u.get(this, "textFieldLabel")?, "text", value)?;
        u.set(
            u.get(this, "textFieldClanName")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_name")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldAbbreviation")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_abbreviation")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldAbbreviationInfo")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_abbreviation_info")],
            )?,
        )?;
        u.set(u.get(this, "textFieldRegister")?, "multiline", Flag(true))?;
        u.send(
            u.class("scaleform.gfx.TextFieldEx")?,
            "setVerticalAlign",
            &[u.get(this, "textFieldRegister")?, u.text("center")],
        )?;
        u.set(
            u.get(this, "textFieldRegister")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_registration_cost")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldInfo1")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_creation_info_label")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldInfo2")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_creation_info_description")],
            )?,
        )?;
        u.set(
            u.get(this, "btnInvitePlayer")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_invite_player_button_label")],
            )?,
        )?;
        u.set(
            u.get(this, "textInputClanName")?,
            "defaultText",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_name_default_text")],
            )?,
        )?;
        u.set(
            u.get(this, "textInputClanAbbreviation")?,
            "defaultText",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_abbreviation_default_text")],
            )?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_accept_button_label")],
            )?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_cancel_button_label")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_playersRequired", Number(10.0))?;
        u.set(this, "_lastClanName", u.text(""))?;
        u.set(this, "_lastClanAbbreviation", u.text(""))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(u.get(this, "lockArea")?, "alpha", Number(0.7))?;
        u.send(this, "setState", &[Number(0.0)])?;
        Ok(Undefined)
    }
}

pub mod manage_clan_window {
    use super::*;
    pub const MANAGE_CLAN_WINDOW: Panel = Panel {
        name: "survarium.clan.ManageClanWindow",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("MEMBERS_TAB", Kind::Int),
            Field("SETTINGS_TAB", Kind::Int),
        ],
        instance: &[
            Field("textFieldClan", Kind::Reference),
            Field("textDailyMessage", Kind::Reference),
            Field("dailyMessage", Kind::Reference),
            Field("textFieldRank", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldLevel", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Field("textFieldStatus", Kind::Reference),
            Field("textFieldClanLevel", Kind::Reference),
            Field("textFieldClanLevelLabel", Kind::Reference),
            Field("mainTabBar", Kind::Reference),
            Field("clanPlayersList", Kind::Reference),
            Field("btnRankUp", Kind::Reference),
            Field("btnRankDown", Kind::Reference),
            Field("btnKickMember", Kind::Reference),
            Field("btnInviteMember", Kind::Reference),
            Field("btnLeaveClan", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("btnChangeDailyMessage", Kind::Reference),
            Field("clanManage", Kind::Reference),
            Field("progressIndicator", Kind::Reference),
            Field("clanProgressHintArea", Kind::Reference),
            Field("clanSettings", Kind::Reference),
            Field("_playersList", Kind::Reference),
            Field("_memberRestrictions", Kind::Reference),
            Field("_clanRanks", Kind::Reference),
            Field("_state", Kind::Uint),
            Field("_dailyMessageText", Kind::String),
            Field("_freeRankSlotsAvailable", Kind::Boolean),
            Field("_ranks", Kind::Reference),
            Field("renderFrames", Kind::Uint),
            Field("_selectedData", Kind::Reference),
            Field("_selectedRankId", Kind::Int),
            Method("setClanProgress", set_clan_progress),
            Method("setState", set_state),
            Method("checkRanksEnabled", check_ranks_enabled),
            Method("setPlayerData", set_player_data),
            Method("setDailyMessage", set_daily_message),
            Method("setRanksData", set_ranks_data),
            Method("fillRanksList", fill_ranks_list),
            Method("checkAddRankEnabled", check_add_rank_enabled),
            Method("setManagePermissions", set_manage_permissions),
            Method("configUI", config_ui),
            Method("onMouseItemClick", on_mouse_item_click),
            Method("checkBoxInviteRightChange", check_box_invite_right_change),
            Method("checkBoxKickRightChange", check_box_kick_right_change),
            Method(
                "checkBoxChangeRankRightChange",
                check_box_change_rank_right_change,
            ),
            Method(
                "checkBoxDailyMessageRightChange",
                check_box_daily_message_right_change,
            ),
            Method(
                "checkBoxBattleCommanderRightChange",
                check_box_battle_commander_right_change,
            ),
            Method("onTextInputFocusOut", on_text_input_focus_out),
            Method("onRender", on_render),
            Method("invitePlayerByName", invite_player_by_name),
            Method("onMessFocusOut", on_mess_focus_out),
            Method("editDailyMessage", edit_daily_message),
            Method("handleInput", handle_input),
            Method("onMainTabBarIndexChange", on_main_tab_bar_index_change),
            Method("onNewIndex", on_new_index),
            Method("rankUpMember", rank_up_member),
            Method("rankDownMember", rank_down_member),
            Method("leaveClan", leave_clan),
            Method("kickMember", kick_member),
            Method("inviteMember", invite_member),
            Method("onDeleteRank", on_delete_rank),
            Method("onCreateRank", on_create_rank),
            Method("onRankNameChange", on_rank_name_change),
            Method("onKeyboardDow", on_keyboard_dow),
            Method("addNewRank", add_new_rank),
            Method("onChangeRankSettings", on_change_rank_settings),
            Method("onLocalization", on_localization),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_clan_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let minimum = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let maximum = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let current = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let players = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let level = Number(f64::from(u.int(Value::arg(args, 4)) as u32));

        u.set(u.get(this, "progressIndicator")?, "minimum", minimum)?;
        u.set(u.get(this, "progressIndicator")?, "maximum", maximum)?;
        u.set(u.get(this, "progressIndicator")?, "value", current)?;
        u.set(
            u.get(this, "clanProgressHintArea")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.set(
            u.get(this, "clanProgressHintArea")?,
            "tipData",
            u.record(&[("name", u.add(&[current, u.text(" / "), maximum]))]),
        )?;
        u.set(
            u.get(this, "textFieldClanLevel")?,
            "text",
            u.send(level, "toString", &[])?,
        )?;
        let players_l = Number(f64::from(u.int(
            if u.truth(u.path(this, &["clanManage", "clanPlayersList", "dataProvider"])?) {
                u.path(
                    this,
                    &["clanManage", "clanPlayersList", "dataProvider", "length"],
                )?
            } else {
                Number(0.0)
            },
        ) as u32));
        u.set(
            u.path(this, &["clanManage", "textFieldPlayers"])?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("clan_players_list_availabe_prefix")],
                )?,
                u.string(players_l),
                u.text("/"),
                u.string(players),
                u.text(" "),
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("clan_players_list_availabe_postfix")],
                )?,
            ]),
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        u.set(this, "_state", value)?;
        let is_admin = Flag(u.equals(u.get(this, "_state")?, Number(4.0)));
        u.send(
            this,
            "checkRanksEnabled",
            &[u.path(this, &["clanSettings", "ranksList", "selectedIndex"])?],
        )?;
        u.set(
            u.path(this, &["clanManage", "btnLeaveClan"])?,
            "label",
            if u.truth(is_admin) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_disband_clan_label")],
                )?
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_leave_clan_label")],
                )?
            },
        )?;
        if u.truth(u.send(
            u.get(this, "mainTabBar")?,
            "getButtonAt",
            &[u.get(u.class("survarium.clan.ManageClanWindow")?, "SETTINGS_TAB")?],
        )?) {
            u.set(
                u.send(
                    u.get(this, "mainTabBar")?,
                    "getButtonAt",
                    &[u.get(u.class("survarium.clan.ManageClanWindow")?, "SETTINGS_TAB")?],
                )?,
                "enabled",
                is_admin,
            )?;
        }
        Ok(Undefined)
    }

    fn check_ranks_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))),
        ));

        let is_admin = Flag(u.equals(u.get(this, "_state")?, Number(4.0)));
        u.set(
            u.path(this, &["clanSettings", "checkBoxInviteRight"])?,
            "enabled",
            u.set(
                u.path(this, &["clanSettings", "checkBoxKickRight"])?,
                "enabled",
                u.set(
                    u.path(this, &["clanSettings", "checkBoxChangeRankRight"])?,
                    "enabled",
                    u.set(
                        u.path(this, &["clanSettings", "checkBoxDailyMessageRight"])?,
                        "enabled",
                        u.set(
                            u.path(this, &["clanSettings", "checkBoxBattleCommanderRight"])?,
                            "enabled",
                            {
                                let test = is_admin;
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(u.compare(index, Number(0.0), Comparison::Greater))
                                }
                            },
                        )?,
                    )?,
                )?,
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_player_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let data: Value;
        let mut i: Value;
        let mut last_id = Number(f64::from(u.int(Number(-1.0))));
        if (!u.equals(
            u.path(this, &["clanManage", "clanPlayersList", "selectedIndex"])?,
            Number(-1.0),
        )) && (u.truth(u.path(this, &["clanManage", "clanPlayersList", "dataProvider"])?))
        {
            last_id = Number(f64::from(u.int(u.get(
                u.at(
                    u.path(this, &["clanManage", "clanPlayersList", "dataProvider"])?,
                    u.path(this, &["clanManage", "clanPlayersList", "selectedIndex"])?,
                )?,
                "id",
            )?)));
        }
        u.set(
            u.path(this, &["clanManage", "clanPlayersList"])?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[value])?,
        )?;
        if u.equals(
            u.path(this, &["clanManage", "clanPlayersList", "selectedIndex"])?,
            Number(-1.0),
        ) {
            u.set(
                u.path(this, &["clanManage", "clanPlayersList"])?,
                "selectedIndex",
                Number(0.0),
            )?;
        } else if !u.equals(last_id, Number(-1.0)) {
            data = u.path(this, &["clanManage", "clanPlayersList", "dataProvider"])?;
            i = Number(0.0);
            while u.compare(i, u.get(data, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.equals(u.get(u.at(data, i)?, "id")?, last_id) {
                    u.set(
                        u.path(this, &["clanManage", "clanPlayersList"])?,
                        "selectedIndex",
                        i,
                    )?;
                    return Ok(Undefined);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            u.set(
                this,
                "_selectedData",
                u.at(
                    value,
                    u.path(this, &["clanManage", "clanPlayersList", "selectedIndex"])?,
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_daily_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_dailyMessageText", value)?;
        u.set(
            u.get(this, "dailyMessage")?,
            "text",
            u.get(this, "_dailyMessageText")?,
        )?;
        Ok(Undefined)
    }

    fn set_ranks_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let free_rank_slots_available = Flag(u.truth(Value::arg(args, 1)));

        let mut rank_data: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            rank_data = u.at(value, i)?;
            if u.truth(u.get(rank_data, "default")?) {
                u.set(
                    rank_data,
                    "name",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.plus(u.text("clan_rank_"), u.get(rank_data, "name")?)],
                    )?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(this, "_freeRankSlotsAvailable", free_rank_slots_available)?;
        u.set(this, "_ranks", value)?;
        u.send(this, "fillRanksList", &[value])?;
        Ok(Undefined)
    }

    fn fill_ranks_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let list = u.path(this, &["clanSettings", "ranksList"])?;
        u.set(
            list,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[value])?,
        )?;
        u.set(
            list,
            "height",
            Number(
                (u.number(u.get(value, "length")?)) * (u.number(u.plus(Number(38.0), Number(5.0)))),
            ),
        )?;
        u.send(list, "validateNow", &[])?;
        if u.equals(u.get(list, "selectedIndex")?, Number(-1.0)) {
            u.set(list, "selectedIndex", Number(0.0))?;
        }
        u.send(this, "checkAddRankEnabled", &[])?;
        u.set(
            u.path(this, &["clanSettings", "btnAddRank"])?,
            "y",
            u.add(&[
                u.get(list, "y")?,
                Number(
                    (u.number(u.get(value, "length")?))
                        * (u.number(u.plus(Number(38.0), Number(5.0)))),
                ),
                Number(10.0),
            ]),
        )?;
        Ok(Undefined)
    }

    fn check_add_rank_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let is_admin = Flag(u.equals(u.get(this, "_state")?, Number(4.0)));
        u.set(u.path(this, &["clanSettings", "btnAddRank"])?, "enabled", {
            let test = is_admin;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_freeRankSlotsAvailable")?
            }
        })?;
        Ok(Undefined)
    }

    fn set_manage_permissions(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let rank_data = value;
        u.set(
            u.path(this, &["clanManage", "btnRankUp"])?,
            "enabled",
            u.get(rank_data, "change_rank_permission")?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnRankDown"])?,
            "enabled",
            u.get(rank_data, "change_rank_permission")?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnKickMember"])?,
            "enabled",
            u.get(rank_data, "kick_permission")?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnInviteMember"])?,
            "enabled",
            u.get(rank_data, "invite_permission")?,
        )?;
        u.set(
            u.get(this, "btnChangeDailyMessage")?,
            "visible",
            u.get(rank_data, "daily_message_permission")?,
        )?;
        u.set(
            u.get(this, "dailyMessage")?,
            "editable",
            u.get(rank_data, "daily_message_permission")?,
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(u.get(this, "clanSettings")?, "visible", Flag(false))?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocalization")?, u.text("clan_manage_label")],
        )?;
        u.set(
            u.path(this, &["clanSettings", "rankName"])?,
            "enabled",
            Flag(false),
        )?;
        u.send(
            u.path(this, &["clanSettings", "ranksList"])?,
            "addEventListener",
            &[
                u.text("listIndexChange"),
                u.get(this, "onChangeRankSettings")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "btnAddRank"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCreateRank")?],
        )?;
        u.send(
            u.path(this, &["clanSettings", "btnDeleteRank"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onDeleteRank")?],
        )?;
        u.set(
            u.path(this, &["clanSettings", "btnDeleteRank"])?,
            "enabled",
            Flag(false),
        )?;
        u.send(
            u.path(this, &["clanSettings", "checkBoxInviteRight"])?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "checkBoxInviteRightChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "checkBoxKickRight"])?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "checkBoxKickRightChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "checkBoxChangeRankRight"])?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "checkBoxChangeRankRightChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "checkBoxDailyMessageRight"])?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "checkBoxDailyMessageRightChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "checkBoxBattleCommanderRight"])?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "checkBoxBattleCommanderRightChange")?,
            ],
        )?;
        u.set(
            u.path(this, &["clanManage", "searchComponent"])?,
            "visible",
            Flag(false),
        )?;
        u.send(
            u.path(this, &["clanManage", "searchComponent"])?,
            "setDropDown",
            &[Flag(false)],
        )?;
        u.send(
            u.path(this, &["clanManage", "btnRankUp"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "rankUpMember")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "btnRankDown"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "rankDownMember")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "btnLeaveClan"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "leaveClan")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "btnKickMember"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "kickMember")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "btnInviteMember"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "inviteMember")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "clanPlayersList"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onNewIndex")?],
        )?;
        u.send(
            u.get(this, "mainTabBar")?,
            "addEventListener",
            &[
                u.text("clikIndexChange"),
                u.get(this, "onMainTabBarIndexChange")?,
            ],
        )?;
        u.set(u.get(this, "mainTabBar")?, "selectedIndex", Number(0.0))?;
        u.send(
            u.path(this, &["clanManage", "searchComponent", "playersList"])?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "invitePlayerByName")?],
        )?;
        u.send(
            u.path(this, &["clanManage", "searchComponent"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextInputFocusOut")?,
            ],
        )?;
        u.send(
            u.get(this, "dailyMessage")?,
            "addEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        u.send(
            u.get(this, "dailyMessage")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onMessFocusOut")?,
            ],
        )?;
        u.send(
            u.get(this, "btnChangeDailyMessage")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "editDailyMessage")?],
        )?;
        Ok(Undefined)
    }

    fn on_mouse_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if u.equals(u.get(e, "buttonIdx")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let active_item: Value = if (u.truth(u.get(e, "target")?))
            && (u.is(
                u.path(e, &["target", "parent"])?,
                u.class("SrvClanListRenderer")?,
            )) {
            u.path(e, &["target", "parent"])?
        } else if (u.truth(u.get(e, "target")?))
            && (u.is(
                u.path(e, &["target", "parent", "parent"])?,
                u.class("SrvClanListRenderer")?,
            ))
        {
            u.path(e, &["target", "parent", "parent"])?
        } else {
            u.get(e, "target")?
        };
        if ((!(u.truth(active_item))) || (u.equals(u.get(active_item, "enabled")?, Flag(false))))
            || (!(u.truth(u.get(active_item, "data")?)))
        {
            return Ok(Undefined);
        }
        let options = u.construct(u.class("Array")?, &[])?;
        _ = u.get(active_item, "data")?;
        if u.truth(u.get(options, "length")?) {
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "show",
                &[options, Number(0.0), Number(0.0), this],
            )?;
        }
        Ok(Undefined)
    }

    fn check_box_invite_right_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("update_invite_permission"),
                u.get(this, "_selectedRankId")?,
                u.path(this, &["clanSettings", "checkBoxInviteRight", "selected"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn check_box_kick_right_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("update_kick_permission"),
                u.get(this, "_selectedRankId")?,
                u.path(this, &["clanSettings", "checkBoxKickRight", "selected"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn check_box_change_rank_right_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("update_change_rank_permission"),
                u.get(this, "_selectedRankId")?,
                u.path(
                    this,
                    &["clanSettings", "checkBoxChangeRankRight", "selected"],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn check_box_daily_message_right_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("update_daily_message_permission"),
                u.get(this, "_selectedRankId")?,
                u.path(
                    this,
                    &["clanSettings", "checkBoxDailyMessageRight", "selected"],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn check_box_battle_commander_right_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("update_battle_commander_permission"),
                u.get(this, "_selectedRankId")?,
                u.path(
                    this,
                    &["clanSettings", "checkBoxBattleCommanderRight", "selected"],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_text_input_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "renderFrames",
            Number((u.number(u.get(this, "renderFrames")?)) + 1.0),
        )?;
        if (u.equals(u.get(this, "renderFrames")?, Number(12.0)))
            || (u.truth(u.path(this, &["stage", "focus"])?))
        {
            u.set(this, "renderFrames", Number(0.0))?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onRender")?,
                ],
            )?;
            if (u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.path(this, &["stage", "focus"])?))
                && (u.truth(u.send(
                    u.path(this, &["clanManage", "searchComponent"])?,
                    "contains",
                    &[u.path(this, &["stage", "focus"])?],
                )?))
            {
                return Ok(Undefined);
            }
            u.send(
                u.path(this, &["clanManage", "searchComponent"])?,
                "cleanUp",
                &[],
            )?;
            u.set(
                u.path(this, &["clanManage", "searchComponent"])?,
                "visible",
                Flag(false),
            )?;
            u.set(
                u.path(this, &["clanManage", "searchComponent"])?,
                "x",
                Number(0.0),
            )?;
        }
        Ok(Undefined)
    }

    fn invite_player_by_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if (!(u.truth(e)))
            || ((u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)))
        {
            return Ok(Undefined);
        }
        let item_data = u.get(e, "itemData")?;
        if u.truth(item_data) {
            u.send(
                u.path(this, &["clanManage", "searchComponent"])?,
                "cleanUp",
                &[],
            )?;
            u.set(
                u.path(this, &["clanManage", "searchComponent"])?,
                "visible",
                Flag(false),
            )?;
            u.set(
                u.path(this, &["clanManage", "searchComponent"])?,
                "x",
                Number(0.0),
            )?;
            u.set(u.get(this, "stage")?, "focus", this)?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("invite_player_to_clan"), u.get(item_data, "name")?],
            )?;
        }
        Ok(Undefined)
    }

    fn on_mess_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(
            u.path(this, &["stage", "focus"])?,
            u.get(this, "dailyMessage")?,
        )) || (u.equals(
            u.path(this, &["stage", "focus"])?,
            u.path(this, &["dailyMessage", "textField"])?,
        )) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "dailyMessage")?,
            "text",
            u.get(this, "_dailyMessageText")?,
        )?;
        u.set(u.get(this, "btnChangeDailyMessage")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn edit_daily_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "stage")?, "focus", u.get(this, "dailyMessage")?)?;
        u.send(
            u.path(this, &["dailyMessage", "textField"])?,
            "setSelection",
            &[
                Number(0.0),
                u.path(this, &["dailyMessage", "text", "length"])?,
            ],
        )?;
        u.set(
            u.get(this, "btnChangeDailyMessage")?,
            "visible",
            Flag(false),
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        if !(u.truth(u.get(details, "shiftKey")?)) {
            'choice1: {
                let case_value = u.get(details, "code")?;
                let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                    0
                } else {
                    1
                };
                if choice == 0 {
                    if u.equals(u.get(details, "value")?, u.text("keyDown"))
                        && (u.truth(u.path(this, &["dailyMessage", "editable"])?))
                        && ((u.equals(
                            u.path(this, &["stage", "focus"])?,
                            u.get(this, "dailyMessage")?,
                        )) || (u.equals(
                            u.path(this, &["stage", "focus"])?,
                            u.path(this, &["dailyMessage", "textField"])?,
                        )))
                    {
                        u.send(
                            u.class("ExternalInterface")?,
                            "call",
                            &[
                                u.text("update_daily_message"),
                                u.path(this, &["dailyMessage", "text"])?,
                            ],
                        )?;
                        u.set(
                            this,
                            "_dailyMessageText",
                            u.path(this, &["dailyMessage", "text"])?,
                        )?;
                        u.set(event, "handled", Flag(true))?;
                        u.set(u.get(this, "stage")?, "focus", this)?;
                    }
                    break 'choice1;
                }
            }
        }
        Ok(Undefined)
    }

    fn on_main_tab_bar_index_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.path(this, &["clanSettings", "visible"])?))
            && (u.equals(
                u.path(this, &["mainTabBar", "selectedIndex"])?,
                u.get(u.class("survarium.clan.ManageClanWindow")?, "MEMBERS_TAB")?,
            ))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("clan_members_tab_opened")],
            )?;
        }
        u.set(
            u.get(this, "clanManage")?,
            "visible",
            Flag(u.equals(
                u.path(this, &["mainTabBar", "selectedIndex"])?,
                u.get(u.class("survarium.clan.ManageClanWindow")?, "MEMBERS_TAB")?,
            )),
        )?;
        u.set(
            u.get(this, "clanSettings")?,
            "visible",
            Flag(u.equals(
                u.path(this, &["mainTabBar", "selectedIndex"])?,
                u.get(u.class("survarium.clan.ManageClanWindow")?, "SETTINGS_TAB")?,
            )),
        )?;
        Ok(Undefined)
    }

    fn on_new_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "_selectedData", u.get(e, "itemData")?)?;
        Ok(Undefined)
    }

    fn rank_up_member(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("rank_up_member"),
                u.path(this, &["_selectedData", "id"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn rank_down_member(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("rank_down_member"),
                u.path(this, &["_selectedData", "id"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn leave_clan(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let call = u.coerce(
            if u.equals(u.get(this, "_state")?, Number(3.0)) {
                u.text("leave_clan")
            } else {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("disband_clan")],
                )?
            },
            Kind::String,
        );
        u.send(u.class("ExternalInterface")?, "call", &[call])?;
        Ok(Undefined)
    }

    fn kick_member(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("kick_member"),
                u.path(this, &["_selectedData", "id"])?,
                u.path(this, &["_selectedData", "name"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn invite_member(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["clanManage", "searchComponent"])?,
            "setFriendsList",
            &[u.send(
                u.class("survarium.friends.FriendsMenu")?,
                "getFriendsList",
                &[],
            )?],
        )?;
        u.set(
            u.path(this, &["clanManage", "searchComponent"])?,
            "visible",
            Flag(true),
        )?;
        u.set(
            u.get(this, "stage")?,
            "focus",
            u.path(this, &["clanManage", "searchComponent", "textInput"])?,
        )?;
        u.set(
            u.path(this, &["clanManage", "searchComponent"])?,
            "x",
            Number(-103.0),
        )?;
        u.set(
            u.path(this, &["clanManage", "searchComponent"])?,
            "y",
            Number(542.0),
        )?;
        Ok(Undefined)
    }

    fn on_delete_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = u.path(this, &["clanSettings", "ranksList"])?;
        if u.equals(u.get(list, "selectedIndex")?, Number(-1.0)) {
            return Ok(Undefined);
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("clan_remove_rank"),
                Number(f64::from(u.int(u.get(list, "selectedIndex")?) as u32)),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_create_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rank_name = u.path(this, &["clanSettings", "rankName"])?;
        u.set(rank_name, "enabled", Flag(true))?;
        u.send(rank_name, "validateNow", &[])?;
        u.set(u.get(this, "stage")?, "focus", rank_name)?;
        u.set(
            rank_name,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("enter_rank_name")],
            )?,
        )?;
        u.send(rank_name, "validateNow", &[])?;
        u.send(this, "onRankNameChange", &[])?;
        u.send(
            rank_name,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onRankNameChange")?,
            ],
        )?;
        u.send(
            rank_name,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "addNewRank")?,
            ],
        )?;
        u.send(
            rank_name,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "onKeyboardDow")?,
            ],
        )?;
        u.send(
            u.cast(u.get(rank_name, "textField")?, u.class("TextField")?),
            "setSelection",
            &[
                Number(0.0),
                u.path(this, &["clanSettings", "rankName", "text", "length"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_rank_name_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rank_name = u.path(this, &["clanSettings", "rankName"])?;
        let new_array = u.send(u.get(this, "_ranks")?, "concat", &[])?;
        u.send(
            new_array,
            "push",
            &[u.record(&[("name", u.get(rank_name, "text")?)])],
        )?;
        u.send(this, "fillRanksList", &[new_array])?;
        let list = u.path(this, &["clanSettings", "ranksList"])?;
        u.set(
            list,
            "selectedIndex",
            Number((u.number(u.get(new_array, "length")?)) - (1.0)),
        )?;
        u.set(
            u.path(this, &["clanSettings", "btnAddRank"])?,
            "enabled",
            Flag(false),
        )?;
        Ok(Undefined)
    }

    fn on_keyboard_dow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ENTER")?) {
            u.send(this, "addNewRank", &[])?;
        }
        Ok(Undefined)
    }

    fn add_new_rank(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["clanSettings", "rankName"])?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onRankNameChange")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "rankName"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "addNewRank")?,
            ],
        )?;
        u.send(
            u.path(this, &["clanSettings", "rankName"])?,
            "removeEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "onKeyboardDow")?,
            ],
        )?;
        u.set(u.get(this, "stage")?, "focus", this)?;
        let new_rank_name = u.coerce(
            u.path(this, &["clanSettings", "rankName", "text"])?,
            Kind::String,
        );
        u.set(
            u.path(this, &["clanSettings", "rankName"])?,
            "enabled",
            Flag(false),
        )?;
        u.send(this, "checkAddRankEnabled", &[])?;
        let failed_rank_name = Flag(u.truth({
            let test = Flag(!(u.truth(new_rank_name)));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    new_rank_name,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("enter_rank_name")],
                    )?,
                ))
            }
        }));
        if u.truth(failed_rank_name) {
            u.send(this, "fillRanksList", &[u.get(this, "_ranks")?])?;
            return Ok(Undefined);
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("clan_create_rank"), new_rank_name],
        )?;
        Ok(Undefined)
    }

    fn on_change_rank_settings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let rank_data = u.get(e, "itemData")?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxInviteRight"])?,
            "selected",
            u.get(rank_data, "invite_permission")?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxKickRight"])?,
            "selected",
            u.get(rank_data, "kick_permission")?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxChangeRankRight"])?,
            "selected",
            u.get(rank_data, "change_rank_permission")?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxDailyMessageRight"])?,
            "selected",
            u.get(rank_data, "daily_message_permission")?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxBattleCommanderRight"])?,
            "selected",
            u.get(rank_data, "battle_commander_permission")?,
        )?;
        u.send(this, "checkRanksEnabled", &[u.get(e, "index")?])?;
        u.set(
            u.path(this, &["clanSettings", "rankName"])?,
            "text",
            u.get(rank_data, "name")?,
        )?;
        u.set(this, "_selectedRankId", u.get(rank_data, "id")?)?;
        u.set(
            u.path(this, &["clanSettings", "btnDeleteRank"])?,
            "enabled",
            Flag(u.equals(u.get(rank_data, "default")?, Flag(false))),
        )?;
        Ok(Undefined)
    }

    fn on_localization(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["clanManage", "btnRankUp"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_rank_up_clan_memeber_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnRankDown"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_rank_down_clan_memeber_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnKickMember"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_kick_clan_memeber_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "btnInviteMember"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_invite_clan_memeber_label")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldClanLevelLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_level_label")],
            )?,
        )?;
        u.set(
            u.get(this, "textDailyMessage")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("daily_message_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "textFieldRank"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_players_rank_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "textFieldLevel"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_players_level_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "textFieldName"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_players_name_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanManage", "textFieldStatus"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_players_status_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "btnAddRank"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_add_rank_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "btnDeleteRank"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_remove_rank_label")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxInviteRight"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("checkbox_clan_invite_permission")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxKickRight"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("checkbox_clan_member_kick_permission")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxChangeRankRight"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("checkbox_clan_change_rank_permission")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxDailyMessageRight"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("checkbox_clan_daily_message_permission")],
            )?,
        )?;
        u.set(
            u.path(this, &["clanSettings", "checkBoxBattleCommanderRight"])?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("checkbox_battle_commander_permission")],
            )?,
        )?;
        {
            let target_obj = u.get(this, "mainTabBar")?;
            u.set(
                target_obj,
                "width",
                u.plus(u.get(target_obj, "width")?, Number(2.0)),
            )?
        };
        u.set(
            u.get(this, "mainTabBar")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("clan_control_tab")],
                    )?,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("clan_options_tab")],
                    )?,
                ])],
            )?,
        )?;
        u.set(u.get(this, "mainTabBar")?, "selectedIndex", Number(0.0))?;
        u.send(u.get(this, "mainTabBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SETTINGS_TAB", Number(1.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_memberRestrictions", u.text(""))?;
        u.set(this, "_clanRanks", u.text(""))?;
        u.set(this, "_dailyMessageText", u.text(""))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(this, "setState", &[Number(3.0)])?;
        Ok(Undefined)
    }
}

pub mod tournament_window {
    use super::*;
    pub const TOURNAMENT_WINDOW: Panel = Panel {
        name: "survarium.clan.TournamentWindow",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("_isCommander", Kind::Boolean),
            Field("TOGGLE_FOLD", Kind::String),
            Method("isCommander", is_commander),
        ],
        instance: &[
            Field("textFieldLabel", Kind::Reference),
            Field("playersList", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("btnHide", Kind::Reference),
            Field("btnAddPlayer", Kind::Reference),
            Field("btnDisbandTeam", Kind::Reference),
            Field("btnLeaveJoin", Kind::Reference),
            Field("btnShow", Kind::Reference),
            Field("btnBecomeCommander", Kind::Reference),
            Field("btnClose", Kind::Reference),
            Field("searchComponent", Kind::Reference),
            Field("background", Kind::Reference),
            Field("smallBackground", Kind::Reference),
            Field("_hasCommander", Kind::Boolean),
            Field("_inTeam", Kind::Boolean),
            Field("_statusLabels", Kind::Reference),
            Field("_isAdmin", Kind::Boolean),
            Field("selectedName", Kind::String),
            Field("renderFrames", Kind::Uint),
            Field("_fullSize", Kind::Boolean),
            Method("isFold", is_fold),
            Method("fold", fold),
            Method("fillFoundPlayers", fill_found_players),
            Method("init", init),
            Method("createClanTeam", create_clan_team),
            Method("updateButtons", update_buttons),
            Method("setPlayersData", set_players_data),
            Method("addSeparators", add_separators),
            Method("configUI", config_ui),
            Method("onBtnBecomeCommander", on_btn_become_commander),
            Method("onBtnLeaveJoin", on_btn_leave_join),
            Method("onPlayerListClicked", on_player_list_clicked),
            Method("disbandTeam", disband_team),
            Method("onMouseItemClick", on_mouse_item_click),
            Method("showContextMenu", show_context_menu),
            Method("moveToTeam", move_to_team),
            Method("removeFromTeam", remove_from_team),
            Method("moveToReserve", move_to_reserve),
            Method("moveToCommander", move_to_commander),
            Method("oustCommander", oust_commander),
            Method("onTextInputFocusOut", on_text_input_focus_out),
            Method("onRender", on_render),
            Method("invitePlayerByName", invite_player_by_name),
            Method("inviteMember", invite_member),
            Method("showFullSize", show_full_size),
            Method("onShowMe", on_show_me),
            Method("onCloseMe", on_close_me),
            Method("showCloseMessage", show_close_message),
            Method("closeWindow", close_window),
            Method("onHideMe", on_hide_me),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn is_commander(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_isCommander")?)))
    }

    fn is_fold(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!(u.truth(u.get(this, "_fullSize")?))))
    }

    fn fold(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_fullSize")?) {
            u.send(this, "onHideMe", &[Null])?;
        }
        Ok(Undefined)
    }

    fn fill_found_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        u.send(
            u.get(this, "searchComponent")?,
            "fillFoundPlayers",
            &[players],
        )?;
        Ok(Undefined)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_isAdmin",
            Flag(u.equals(
                u.send(u.class("survarium.clan.ClanWindow")?, "getState", &[])?,
                Number(4.0),
            )),
        )?;
        u.set(
            u.get(this, "btnDisbandTeam")?,
            "label",
            if u.truth(u.get(this, "_isAdmin")?) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_disband_clan_team")],
                )?
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_leave_clan_team")],
                )?
            },
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("clan_team_window_opened")],
        )?;
        u.send(this, "updateButtons", &[])?;
        Ok(Undefined)
    }

    fn create_clan_team(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("create_clan_team")],
        )?;
        Ok(Undefined)
    }

    fn update_buttons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let button_width: Value;
        let is_leader =
            Flag(u.truth(u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?));
        u.set(u.get(this, "btnDisbandTeam")?, "visible", {
            let test = is_leader;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_fullSize")?
            }
        })?;
        u.set(u.get(this, "btnAddPlayer")?, "visible", {
            let test = is_leader;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_fullSize")?
            }
        })?;
        u.set(u.get(this, "btnLeaveJoin")?, "visible", {
            let test = Flag(!(u.truth(is_leader)));
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_fullSize")?
            }
        })?;
        u.set(
            u.get(this, "btnDisbandTeam")?,
            "enabled",
            u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?,
        )?;
        u.set(u.get(this, "btnBecomeCommander")?, "visible", {
            let test = {
                let test = u.get(u.class("survarium.controls.PlayerInfo")?, "isTeamCommander")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(this, "_hasCommander")?)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_fullSize")?
            }
        })?;
        u.set(
            u.get(this, "btnBecomeCommander")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_become_commander")],
            )?,
        )?;
        u.set(u.get(this, "btnLeaveJoin")?, "enabled", Flag(true))?;
        if u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isTeamCommander")?) {
            if u.truth(u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?) {
                u.set(
                    u.get(this, "btnLeaveJoin")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("btn_create_clan_team")],
                    )?,
                )?;
            } else if !(u.truth(u.get(this, "_inTeam")?)) {
                u.set(
                    u.get(this, "btnLeaveJoin")?,
                    "enabled",
                    Flag(
                        !(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?)),
                    ),
                )?;
                u.set(
                    u.get(this, "btnLeaveJoin")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("btn_join_team")],
                    )?,
                )?;
            } else {
                u.set(
                    u.get(this, "btnLeaveJoin")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("btn_leave_clan_team")],
                    )?,
                )?;
            }
        } else if !(u.truth(u.get(this, "_inTeam")?)) {
            u.set(
                u.get(this, "btnLeaveJoin")?,
                "enabled",
                Flag(!(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?))),
            )?;
            u.set(
                u.get(this, "btnLeaveJoin")?,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_join_team")],
                )?,
            )?;
        } else {
            u.set(
                u.get(this, "btnLeaveJoin")?,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("btn_leave_clan_team")],
                )?,
            )?;
        }
        u.send(u.get(this, "btnLeaveJoin")?, "validateNow", &[])?;
        if !(u.truth(u.path(this, &["btnBecomeCommander", "visible"])?)) {
            button_width = Number(f64::from(u.int(u.plus(
                u.path(this, &["btnLeaveJoin", "textField", "textWidth"])?,
                Number(15.0),
            ))));
            u.set(u.get(this, "btnLeaveJoin")?, "width", button_width)?;
            u.set(
                u.get(this, "btnLeaveJoin")?,
                "x",
                Number(
                    ((u.number(u.path(this, &["background", "width"])?))
                        - (u.number(button_width)))
                        / (2.0),
                ),
            )?;
        } else {
            u.set(u.get(this, "btnLeaveJoin")?, "x", Number(170.0))?;
            u.set(u.get(this, "btnLeaveJoin")?, "width", Number(140.0))?;
        }
        Ok(Undefined)
    }

    fn set_players_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        let mut status: Value;
        u.set(this, "_hasCommander", {
            let test = u.get(players, "length")?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(u.at(players, Number(0.0))?, "status")?, Number(0.0)))
            }
        })?;
        u.set(
            u.class("survarium.clan.TournamentWindow")?,
            "_isCommander",
            {
                let test = u.get(this, "_hasCommander")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        u.get(u.at(players, Number(0.0))?, "name")?,
                        u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?,
                    ))
                }
            },
        )?;
        u.set(this, "_inTeam", Flag(false))?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(players, "length")?, Comparison::Less) {
            u.iteration()?;
            status = Number(f64::from(u.int(u.get(u.at(players, i)?, "status")?) as u32));
            u.set(u.at(players, i)?, "movableUp", {
                let test = u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?;
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = Flag(u.equals(status, Number(3.0)));
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(status, Number(2.0)))
                        }
                    }
                }
            })?;
            u.set(u.at(players, i)?, "movableDown", {
                let test = u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(status, Number(1.0)))
                }
            })?;
            u.set(u.at(players, i)?, "favoritable", u.get(this, "_isAdmin")?)?;
            if u.equals(
                u.get(u.at(players, i)?, "name")?,
                u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?,
            ) {
                u.set(this, "_inTeam", Flag(true))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(
            u.class("survarium.controls.PlayerInfo")?,
            "isInTeam",
            u.get(this, "_inTeam")?,
        )?;
        u.send(this, "addSeparators", &[players])?;
        u.set(
            u.get(this, "playersList")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[players])?,
        )?;
        u.send(this, "updateButtons", &[])?;
        Ok(Undefined)
    }

    fn add_separators(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        let mut i: Value;
        let mut separator: Value;
        let mut last_status = Number(0.0);
        if u.truth(players) {
            i = Number(0.0);

            while u.compare(i, u.get(players, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.truth(u.at(players, i)?)
                    && !u.equals(last_status, u.get(u.at(players, i)?, "status")?)
                {
                    separator = u.record(&[
                        (
                            "status_text",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.at(
                                    u.get(this, "_statusLabels")?,
                                    u.get(u.at(players, i)?, "status")?,
                                )?],
                            )?,
                        ),
                        ("isSeparator", Flag(true)),
                        ("status", Number(-1.0)),
                    ]);
                    last_status = Number(f64::from(u.int(u.get(u.at(players, i)?, "status")?)));
                    u.send(players, "splice", &[i, Number(0.0), separator])?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "playersList")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onMouseItemClick")?,
            ],
        )?;
        u.send(
            u.get(this, "btnHide")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onHideMe")?],
        )?;
        u.send(
            u.get(this, "btnClose")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCloseMe")?],
        )?;
        u.send(
            u.get(this, "btnAddPlayer")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "inviteMember")?],
        )?;
        u.send(
            u.get(this, "btnDisbandTeam")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "disbandTeam")?],
        )?;
        u.send(
            u.get(this, "btnShow")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onShowMe")?],
        )?;
        u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "searchComponent")?,
            "setDropDown",
            &[Flag(false)],
        )?;
        u.send(
            u.path(this, &["searchComponent", "playersList"])?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "invitePlayerByName")?],
        )?;
        u.send(
            u.get(this, "searchComponent")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextInputFocusOut")?,
            ],
        )?;
        u.send(
            u.get(this, "playersList")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPlayerListClicked")?],
        )?;
        u.send(
            u.get(this, "btnLeaveJoin")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onBtnLeaveJoin")?],
        )?;
        u.send(
            u.get(this, "btnBecomeCommander")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onBtnBecomeCommander")?],
        )?;
        u.set(u.get(this, "textFieldLabel")?, "mouseEnabled", Flag(false))?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("clan_team_window_label")],
            )?,
        )?;
        u.set(
            u.get(this, "icon")?,
            "x",
            Number(
                ((u.number(u.plus(
                    u.get(
                        u.send(
                            u.get(this, "textFieldLabel")?,
                            "getLineMetrics",
                            &[Number(0.0)],
                        )?,
                        "x",
                    )?,
                    u.path(this, &["textFieldLabel", "x"])?,
                ))) - (u.number(u.path(this, &["icon", "width"])?)))
                    - (2.0),
            ),
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[
                u.get(this, "btnAddPlayer")?,
                u.text("btn_clan_team_invite_memeber"),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_btn_become_commander(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "createClanTeam", &[])?;
        Ok(Undefined)
    }

    fn on_btn_leave_join(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.path(this, &["btnLeaveJoin", "label"])?,
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_create_clan_team")],
            )?,
        ) {
            u.send(this, "createClanTeam", &[])?;
        }
        if u.equals(
            u.path(this, &["btnLeaveJoin", "label"])?,
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_join_team")],
            )?,
        ) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("request_to_join_clan_team")],
            )?;
        }
        if u.equals(
            u.path(this, &["btnLeaveJoin", "label"])?,
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_leave_clan_team")],
            )?,
        ) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("leave_clan_team")],
            )?;
        }
        Ok(Undefined)
    }

    fn on_player_list_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let player: Value;
        if ((u.equals(
            u.path(event, &["target", "name"])?,
            u.text("btnAddToFavorite"),
        )) || (u.equals(
            u.path(event, &["target", "name"])?,
            u.text("btnMovePlayerUp"),
        ))) || (u.equals(u.path(event, &["target", "name"])?, u.text("btnMovePlayer")))
        {
            player = u.path(event, &["target", "parent", "data"])?;
            if u.equals(
                u.path(event, &["target", "name"])?,
                u.text("btnAddToFavorite"),
            ) {
                u.set(this, "selectedName", u.get(player, "name")?)?;
                u.send(this, "moveToCommander", &[])?;
            } else if (u.equals(
                u.path(event, &["target", "name"])?,
                u.text("btnMovePlayerUp"),
            )) || (u.equals(u.path(event, &["target", "name"])?, u.text("btnMovePlayer")))
            {
                u.set(this, "selectedName", u.get(player, "name")?)?;
                if (u.equals(u.get(player, "status")?, Number(1.0)))
                    || (u.equals(u.get(player, "status")?, Number(3.0)))
                {
                    u.send(this, "moveToReserve", &[])?;
                } else if u.equals(u.get(player, "status")?, Number(2.0)) {
                    u.send(this, "moveToTeam", &[])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn disband_team(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_isAdmin")?))
            || (u.truth(u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("disband_clan_team")],
            )?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("leave_clan_team")],
            )?;
        }
        Ok(Undefined)
    }

    fn on_mouse_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let renderer: Value = if (u.truth(u.get(event, "target")?))
            && (u.is(
                u.path(event, &["target", "parent"])?,
                u.class("SrvClanTeamListRenderer")?,
            )) {
            u.path(event, &["target", "parent"])?
        } else if (u.truth(u.get(event, "target")?))
            && (u.is(
                u.path(event, &["target", "parent", "parent"])?,
                u.class("SrvClanTeamListRenderer")?,
            ))
        {
            u.path(event, &["target", "parent", "parent"])?
        } else {
            u.get(event, "target")?
        };
        if (u.equals(u.get(event, "buttonIdx")?, Number(0.0)))
            || (u.equals(u.path(this, &["playersList", "enabled"])?, Flag(false)))
        {
            return Ok(Undefined);
        }
        u.send(this, "showContextMenu", &[renderer])?;
        Ok(Undefined)
    }

    fn show_context_menu(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);

        if ((!(u.truth(renderer))) || (u.equals(u.get(renderer, "enabled")?, Flag(false))))
            || (!(u.truth(u.get(renderer, "data")?)))
        {
            return Ok(Undefined);
        }
        let player = u.get(renderer, "data")?;
        _ = Flag(u.equals(
            u.send(u.class("survarium.clan.ClanWindow")?, "getState", &[])?,
            Number(4.0),
        ));
        let is_leader =
            Flag(u.truth(u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?));
        let menu_items = u.construct(u.class("Array")?, &[])?;
        if u.equals(u.get(player, "status")?, Number(0.0)) {
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("oust_commander")],
                        )?,
                    ),
                    ("click_function", u.get(this, "oustCommander")?),
                ])],
            )?;
        }
        if ((u.equals(u.get(player, "status")?, Number(1.0))) && (u.truth(is_leader)))
            && (u.truth(u.get(this, "_inTeam")?))
        {
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("move_to_reserve")],
                        )?,
                    ),
                    ("click_function", u.get(this, "moveToReserve")?),
                ])],
            )?;
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("remove_from_team")],
                        )?,
                    ),
                    ("click_function", u.get(this, "removeFromTeam")?),
                ])],
            )?;
        }
        if ((u.equals(u.get(player, "status")?, Number(2.0))) && (u.truth(is_leader)))
            && (u.truth(u.get(this, "_inTeam")?))
        {
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("move_to_team")],
                        )?,
                    ),
                    ("click_function", u.get(this, "moveToTeam")?),
                ])],
            )?;
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("remove_from_team")],
                        )?,
                    ),
                    ("click_function", u.get(this, "removeFromTeam")?),
                ])],
            )?;
        }
        if ((u.equals(u.get(player, "status")?, Number(3.0))) && (u.truth(is_leader)))
            && (u.truth(u.get(this, "_inTeam")?))
        {
            u.send(
                menu_items,
                "push",
                &[u.record(&[
                    (
                        "name",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("move_to_reserve")],
                        )?,
                    ),
                    ("click_function", u.get(this, "moveToReserve")?),
                ])],
            )?;
        }
        if u.truth(u.get(menu_items, "length")?) {
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "show",
                &[menu_items, Number(0.0), Number(0.0), this],
            )?;
        }
        u.set(this, "selectedName", u.get(player, "name")?)?;
        Ok(Undefined)
    }

    fn move_to_team(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("change_status_clan_team_member"),
                u.get(this, "selectedName")?,
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn remove_from_team(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("remove_team_member"), u.get(this, "selectedName")?],
        )?;
        Ok(Undefined)
    }

    fn move_to_reserve(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("change_status_clan_team_member"),
                u.get(this, "selectedName")?,
                Number(2.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn move_to_commander(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("set_another_clan_team_commander"),
                u.get(this, "selectedName")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn oust_commander(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("oust_commander")],
        )?;
        Ok(Undefined)
    }

    fn on_text_input_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "renderFrames",
            Number((u.number(u.get(this, "renderFrames")?)) + 1.0),
        )?;
        if (u.equals(u.get(this, "renderFrames")?, Number(12.0)))
            || (u.truth(u.path(this, &["stage", "focus"])?))
        {
            u.set(this, "renderFrames", Number(0.0))?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onRender")?,
                ],
            )?;
            if (u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.path(this, &["stage", "focus"])?))
                && (u.truth(u.send(
                    u.get(this, "searchComponent")?,
                    "contains",
                    &[u.path(this, &["stage", "focus"])?],
                )?))
            {
                return Ok(Undefined);
            }
            u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
            u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
            u.set(u.get(this, "searchComponent")?, "x", Number(0.0))?;
        }
        Ok(Undefined)
    }

    fn invite_player_by_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if (!(u.truth(event)))
            || ((u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)))
        {
            return Ok(Undefined);
        }
        let selected_item = u.get(event, "itemData")?;
        if u.truth(selected_item) {
            u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
            u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
            u.set(u.get(this, "searchComponent")?, "x", Number(0.0))?;
            u.set(u.get(this, "stage")?, "focus", this)?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("invite_player_to_clan_team"),
                    u.get(selected_item, "name")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn invite_member(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "searchComponent")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "stage")?,
            "focus",
            u.get(this, "searchComponent")?,
        )?;
        let members = u.send(u.class("survarium.clan.ClanWindow")?, "getMembersList", &[])?;
        u.send(
            u.get(this, "searchComponent")?,
            "setFriendsList",
            &[members],
        )?;
        Ok(Undefined)
    }

    fn show_full_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_full = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_fullSize", is_full)?;
        u.set(
            u.get(this, "btnClose")?,
            "visible",
            u.set(
                u.get(this, "btnHide")?,
                "visible",
                u.set(
                    u.get(this, "background")?,
                    "visible",
                    u.set(
                        u.get(this, "btnAddPlayer")?,
                        "visible",
                        u.set(
                            u.get(this, "btnDisbandTeam")?,
                            "visible",
                            u.set(u.get(this, "playersList")?, "visible", is_full)?,
                        )?,
                    )?,
                )?,
            )?,
        )?;
        u.set(
            u.get(this, "btnBecomeCommander")?,
            "visible",
            u.set(u.get(this, "btnLeaveJoin")?, "visible", is_full)?,
        )?;
        if u.truth(is_full) {
            u.send(this, "updateButtons", &[])?;
        }
        u.set(
            u.get(this, "btnShow")?,
            "visible",
            u.set(
                u.get(this, "smallBackground")?,
                "visible",
                Flag(!(u.truth(is_full))),
            )?,
        )?;
        Ok(Undefined)
    }

    fn on_show_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("clan_team_window_opened")],
        )?;
        u.send(this, "gotoAndStop", &[Number(1.0)])?;
        u.send(this, "showFullSize", &[Flag(true)])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.clan.TournamentWindow")?, "TOGGLE_FOLD")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_close_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "showCloseMessage", &[])?;
        Ok(Undefined)
    }

    fn show_close_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_data = u.record(&[
            (
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[
                        if u.truth(
                            u.get(u.class("survarium.clan.TournamentWindow")?, "_isCommander")?,
                        ) {
                            u.text("clan_window_close_message_commander")
                        } else {
                            u.text("clan_window_close_message")
                        },
                    ],
                )?,
            ),
            ("onYes", u.get(this, "closeWindow")?),
            (
                "label_ok",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ok")],
                )?,
            ),
            (
                "label_cancel",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cancel")],
                )?,
            ),
        ]);
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("apply"),
                message_data,
                Flag(true),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn close_window(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn on_hide_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "gotoAndStop", &[Number(2.0)])?;
        u.send(this, "showFullSize", &[Flag(false)])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.clan.TournamentWindow")?, "TOGGLE_FOLD")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TOGGLE_FOLD", u.text("toggleFold"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_statusLabels",
            u.list(&[
                u.text("clan_team_commander"),
                u.text("clan_team_soldier"),
                u.text("clan_team_reserve"),
                u.text("clan_team_invites"),
                u.text(""),
            ]),
        )?;
        u.set(this, "_fullSize", Flag(true))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(this, "showFullSize", &[Flag(true)])?;
        Ok(Undefined)
    }
}
