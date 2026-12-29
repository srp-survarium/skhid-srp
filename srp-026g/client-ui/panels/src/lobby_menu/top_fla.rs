use super::*;

pub mod clan_game_43 {
    use super::*;
    pub const CLAN_GAME_43: Panel = Panel {
        name: "top_fla.clanGame_43",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("checkBoxClan", Kind::Reference),
            Field("checkBoxRankBattle", Kind::Reference),
            Field("sectionBack", Kind::Reference),
            Field("checkBoxTournamentBattle", Kind::Reference),
            Method(
                "__setProp_checkBoxRankBattle_clanGame_",
                __set_prop_check_box_rank_battle_clan_game_,
            ),
            Method(
                "__setProp_checkBoxTournamentBattle_clanGame_",
                __set_prop_check_box_tournament_battle_clan_game_,
            ),
            Method(
                "__setProp_checkBoxClan_clanGame_",
                __set_prop_check_box_clan_clan_game_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_check_box_rank_battle_clan_game_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxRankBattle")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "checkBoxRankBattle")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxRankBattle")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxRankBattle")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxRankBattle")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxRankBattle")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkBoxRankBattle")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxRankBattle")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_check_box_tournament_battle_clan_game_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTournamentBattle")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "checkBoxTournamentBattle")?, "data", u.text(""))?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "enabled",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "focusable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "label",
            u.text(""),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "selected",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "visible",
            Flag(true),
        )?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTournamentBattle")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_check_box_clan_clan_game_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxClan")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "checkBoxClan")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkBoxClan")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxClan")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxClan")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxClan")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxClan")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxClan")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkBoxClan")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxClan")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_checkBoxRankBattle_clanGame_", &[])?;
        u.send(this, "__setProp_checkBoxTournamentBattle_clanGame_", &[])?;
        u.send(this, "__setProp_checkBoxClan_clanGame_", &[])?;
        Ok(Undefined)
    }
}

pub mod free_game_section_33 {
    use super::*;
    pub const FREE_GAME_SECTION_33: Panel = Panel {
        name: "top_fla.freeGameSection_33",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("sectionBack", Kind::Reference),
            Field("checkBoxPVE", Kind::Reference),
            Method(
                "__setProp_checkBoxPVE_freeGameSection_",
                __set_prop_check_box_pve_free_game_section_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_check_box_pve_free_game_section_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxPVE")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "checkBoxPVE")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkBoxPVE")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxPVE")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxPVE")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxPVE")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxPVE")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxPVE")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkBoxPVE")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxPVE")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_checkBoxPVE_freeGameSection_", &[])?;
        Ok(Undefined)
    }
}

pub mod panel_friends_block_3 {
    use super::*;
    pub const PANEL_FRIENDS_BLOCK_3: Panel = Panel {
        name: "top_fla.panel_friends_block_3",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tx_online", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "tx_online")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "tx_online")?,
            "defaultTextFormat",
            u.send(u.get(this, "tx_online")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod panel_games_online_block_4 {
    use super::*;
    pub const PANEL_GAMES_ONLINE_BLOCK_4: Panel = Panel {
        name: "top_fla.panel_games_online_block_4",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tx_online", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "tx_online")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "tx_online")?,
            "defaultTextFormat",
            u.send(u.get(this, "tx_online")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod pvp_game_section_37 {
    use super::*;
    pub const PVP_GAME_SECTION_37: Panel = Panel {
        name: "top_fla.pvpGameSection_37",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("checkBoxTeam", Kind::Reference),
            Field("sectionBack", Kind::Reference),
            Field("checkBoxCharging", Kind::Reference),
            Field("checkBoxPVP", Kind::Reference),
            Method(
                "__setProp_checkBoxCharging_pvpGameSection_",
                __set_prop_check_box_charging_pvp_game_section_,
            ),
            Method(
                "__setProp_checkBoxTeam_pvpGameSection_",
                __set_prop_check_box_team_pvp_game_section_,
            ),
            Method(
                "__setProp_checkBoxPVP_pvpGameSection_",
                __set_prop_check_box_pvp_pvp_game_section_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_check_box_charging_pvp_game_section_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxCharging")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "checkBoxCharging")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkBoxCharging")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxCharging")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxCharging")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxCharging")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxCharging")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxCharging")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkBoxCharging")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxCharging")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_check_box_team_pvp_game_section_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTeam")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "checkBoxTeam")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkBoxTeam")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxTeam")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxTeam")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxTeam")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxTeam")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxTeam")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkBoxTeam")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTeam")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_check_box_pvp_pvp_game_section_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxPVP")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "checkBoxPVP")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkBoxPVP")?, "data", u.text(""))?;
        u.set(u.get(this, "checkBoxPVP")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkBoxPVP")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkBoxPVP")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkBoxPVP")?, "label", u.text(""))?;
        u.set(u.get(this, "checkBoxPVP")?, "selected", Flag(true))?;
        u.set(u.get(this, "checkBoxPVP")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxPVP")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_checkBoxCharging_pvpGameSection_", &[])?;
        u.send(this, "__setProp_checkBoxTeam_pvpGameSection_", &[])?;
        u.send(this, "__setProp_checkBoxPVP_pvpGameSection_", &[])?;
        Ok(Undefined)
    }
}

pub mod top_faction_icons_80 {
    use super::*;
    pub const TOP_FACTION_ICONS_80: Panel = Panel {
        name: "top_fla.topFactionIcons_80",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod top_panel_left_container_56 {
    use super::*;
    pub const TOP_PANEL_LEFT_CONTAINER_56: Panel = Panel {
        name: "top_fla.topPanelLeftContainer_56",
        base: "MovieClip",
        interfaces: &[],
        shared: &[Field("FACE_GAP", Kind::Number)],
        instance: &[
            Field("btn_add_regular_money", Kind::Reference),
            Field("top_rank_icon", Kind::Reference),
            Field("hintButton", Kind::Reference),
            Field("txLevel", Kind::Reference),
            Field("progress_indicator", Kind::Reference),
            Field("btn_add_premium_money", Kind::Reference),
            Field("btnChangeName", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Field("btn_lobby", Kind::Reference),
            Field("btn_face", Kind::Reference),
            Method("placeLobbyButton", place_lobby_button),
            Method("lobbyLabel", lobby_label),
            Method("placeFaceButton", place_face_button),
            Method(
                "__setProp_hintButton_topPanelLeftContainer_",
                __set_prop_hint_button_top_panel_left_container_,
            ),
            Method(
                "__setProp_btn_add_regular_money_topPanelLeftContainer_",
                __set_prop_btn_add_regular_money_top_panel_left_container_,
            ),
            Method(
                "__setProp_btn_add_premium_money_topPanelLeftContainer_",
                __set_prop_btn_add_premium_money_top_panel_left_container_,
            ),
            Method(
                "__setProp_progress_indicator_topPanelLeftContainer_",
                __set_prop_progress_indicator_top_panel_left_container_,
            ),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place_lobby_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slot = u.send(this, "getChildByName", &[u.text("btn_premium")])?;
        let button = u.construct(
            u.class("survarium.controls.PanelButton")?,
            &[u.get(slot, "width")?, u.get(slot, "height")?],
        )?;
        u.set(button, "name", u.text("btn_lobby"))?;
        u.set(button, "x", u.get(slot, "x")?)?;
        u.set(button, "y", u.get(slot, "y")?)?;
        u.send(
            this,
            "addChildAt",
            &[button, u.send(this, "getChildIndex", &[slot])?],
        )?;
        u.send(this, "removeChild", &[slot])?;
        u.set(this, "btn_lobby", button)?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "lobbyLabel")?, u.text("st_srp_lobby_title")],
        )?;
        Ok(Undefined)
    }

    fn lobby_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "btn_lobby")?, "text", text)?;
        Ok(Undefined)
    }

    fn place_face_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let lobby = u.get(this, "btn_lobby")?;
        let button = u.construct(
            u.class("survarium.face.FaceButton")?,
            &[u.get(lobby, "boxWidth")?, u.get(lobby, "boxHeight")?],
        )?;
        u.set(
            button,
            "x",
            Number(
                ((u.number(u.get(lobby, "x")?))
                    - (u.number(u.get(u.class("top_fla.topPanelLeftContainer_56")?, "FACE_GAP")?)))
                    - (u.number(u.get(lobby, "boxWidth")?)),
            ),
        )?;
        u.set(button, "y", u.get(lobby, "y")?)?;
        u.send(
            this,
            "addChildAt",
            &[button, u.send(this, "getChildIndex", &[lobby])?],
        )?;
        u.set(this, "btn_face", button)?;
        Ok(Undefined)
    }

    fn __set_prop_hint_button_top_panel_left_container_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "hintButton")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "hintButton")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "hintButton")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "hintButton")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.set(u.get(this, "hintButton")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "hintButton")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_btn_add_regular_money_top_panel_left_container_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_add_regular_money")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "btn_add_regular_money")?,
            "autoRepeat",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "btn_add_regular_money")?, "data", u.text(""))?;
        u.set(u.get(this, "btn_add_regular_money")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "focusable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "label",
            u.text("label"),
        )?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "selected",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_regular_money")?,
            "tooltipRendererName",
            u.text(""),
        )?;
        u.set(u.get(this, "btn_add_regular_money")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btn_add_regular_money")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_add_regular_money")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_btn_add_premium_money_top_panel_left_container_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_add_premium_money")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "btn_add_premium_money")?,
            "autoRepeat",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "btn_add_premium_money")?, "data", u.text(""))?;
        u.set(u.get(this, "btn_add_premium_money")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "focusable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "label",
            u.text("label"),
        )?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "selected",
            Flag(false),
        )?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "tooltipRendererName",
            u.text(""),
        )?;
        u.set(u.get(this, "btn_add_premium_money")?, "toggle", Flag(false))?;
        u.set(
            u.get(this, "btn_add_premium_money")?,
            "visible",
            Flag(false),
        )?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_add_premium_money")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_progress_indicator_top_panel_left_container_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_indicator")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "progress_indicator")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "progress_indicator")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "progress_indicator")?, "maximum", Number(100.0))?;
        u.set(u.get(this, "progress_indicator")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "progress_indicator")?, "value", Number(0.0))?;
        u.set(u.get(this, "progress_indicator")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_indicator")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FACE_GAP", Number(8.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_hintButton_topPanelLeftContainer_", &[])?;
        u.send(
            this,
            "__setProp_btn_add_regular_money_topPanelLeftContainer_",
            &[],
        )?;
        u.send(
            this,
            "__setProp_btn_add_premium_money_topPanelLeftContainer_",
            &[],
        )?;
        u.send(
            this,
            "__setProp_progress_indicator_topPanelLeftContainer_",
            &[],
        )?;
        u.send(this, "placeLobbyButton", &[])?;
        u.send(this, "placeFaceButton", &[])?;
        u.set(u.get(this, "top_rank_icon")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod top_panel_right_78 {
    use super::*;
    pub const TOP_PANEL_RIGHT_78: Panel = Panel {
        name: "top_fla.top_panel_right_78",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnShowDailyMessage", Kind::Reference),
            Field("factionHint", Kind::Reference),
            Field("factionProgressIndicator", Kind::Reference),
            Field("textFieldFactionName", Kind::Reference),
            Field("hintButtonFactionProgress", Kind::Reference),
            Field("textFieldFactionProgress", Kind::Reference),
            Field("btnActiveFaction", Kind::Reference),
            Method(
                "__setProp_factionProgressIndicator_top_panel_right_",
                __set_prop_faction_progress_indicator_top_panel_right_,
            ),
            Method(
                "__setProp_factionHint_top_panel_right_",
                __set_prop_faction_hint_top_panel_right_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_faction_progress_indicator_top_panel_right_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "factionProgressIndicator")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "factionProgressIndicator")?,
            "enabled",
            Flag(true),
        )?;
        u.set(
            u.get(this, "factionProgressIndicator")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "factionProgressIndicator")?,
            "maximum",
            Number(100.0),
        )?;
        u.set(
            u.get(this, "factionProgressIndicator")?,
            "minimum",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "factionProgressIndicator")?,
            "value",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "factionProgressIndicator")?,
            "visible",
            Flag(true),
        )?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "factionProgressIndicator")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn __set_prop_faction_hint_top_panel_right_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "factionHint")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "factionHint")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "factionHint")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "factionHint")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.set(u.get(this, "factionHint")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "factionHint")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "__setProp_factionProgressIndicator_top_panel_right_",
            &[],
        )?;
        u.send(this, "__setProp_factionHint_top_panel_right_", &[])?;
        Ok(Undefined)
    }
}

pub mod top_rank_label_60 {
    use super::*;
    pub const TOP_RANK_LABEL_60: Panel = Panel {
        name: "top_fla.topRankLabel_60",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Write("text", set_text),
            Read("ring", get_ring),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "textField")?, "text", value)?;
        Ok(Undefined)
    }

    fn get_ring(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "getChildAt", &[Number(0.0)])
    }

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod training_game_44 {
    use super::*;
    pub const TRAINING_GAME_44: Panel = Panel {
        name: "top_fla.trainingGame_44",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("sectionBack", Kind::Reference),
            Field("checkBoxTrainingBattle", Kind::Reference),
            Method(
                "__setProp_checkBoxTrainingBattle_trainingGame_",
                __set_prop_check_box_training_battle_training_game_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_check_box_training_battle_training_game_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTrainingBattle")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "checkBoxTrainingBattle")?, "data", u.text(""))?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "enabled",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "focusable",
            Flag(true),
        )?;
        u.set(u.get(this, "checkBoxTrainingBattle")?, "label", u.text(""))?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "selected",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "visible",
            Flag(true),
        )?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkBoxTrainingBattle")?,
                u.text("componentInspectorSetting"),
                Flag(false),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_checkBoxTrainingBattle_trainingGame_", &[])?;
        Ok(Undefined)
    }
}

pub mod x2progress_83 {
    use super::*;
    pub const X2PROGRESS_83: Panel = Panel {
        name: "top_fla.x2progress_83",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}
