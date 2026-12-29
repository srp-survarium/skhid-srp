use super::*;

pub mod clan_invite_cross_49 {
    use super::*;
    pub const CLAN_INVITE_CROSS_49: Panel = Panel {
        name: "panel_clan_fla.ClanInviteCross_49",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod clan_manage_panel_36 {
    use super::*;
    pub const CLAN_MANAGE_PANEL_36: Panel = Panel {
        name: "panel_clan_fla.clanManagePanel_36",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldRank", Kind::Reference),
            Field("clanPlayersList", Kind::Reference),
            Field("btnRankUp", Kind::Reference),
            Field("textFieldPlayers", Kind::Reference),
            Field("btnInviteMember", Kind::Reference),
            Field("btnKickMember", Kind::Reference),
            Field("btnRankDown", Kind::Reference),
            Field("searchComponent", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Field("textFieldStatus", Kind::Reference),
            Field("textFieldLevel", Kind::Reference),
            Field("btnLeaveClan", Kind::Reference),
            Method(
                "__setProp_clanPlayersList_clanManagePanel_",
                __set_prop_clan_players_list_clan_manage_panel_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_clan_players_list_clan_manage_panel_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "clanPlayersList")?,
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

        u.set(u.get(this, "clanPlayersList")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "clanPlayersList")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "itemRendererName",
            u.text("SrvClanListRenderer"),
        )?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "clanPlayersList")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "clanPlayersList")?, "rowHeight", Number(32.0))?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "scrollBar",
            u.text("SrvScrollBarSkinned"),
        )?;
        u.set(u.get(this, "clanPlayersList")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "clanPlayersList")?,
            "wrapping",
            u.text("normal"),
        )?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "clanPlayersList")?,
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
        u.send(this, "__setProp_clanPlayersList_clanManagePanel_", &[])?;
        Ok(Undefined)
    }
}

pub mod clan_settingspanel_41 {
    use super::*;
    pub const CLAN_SETTINGSPANEL_41: Panel = Panel {
        name: "panel_clan_fla.clanSettingspanel_41",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("rankName", Kind::Reference),
            Field("checkBoxKickRight", Kind::Reference),
            Field("checkBoxBattleCommanderRight", Kind::Reference),
            Field("checkBoxChangeRankRight", Kind::Reference),
            Field("btnAddRank", Kind::Reference),
            Field("btnDeleteRank", Kind::Reference),
            Field("checkBoxDailyMessageRight", Kind::Reference),
            Field("checkBoxInviteRight", Kind::Reference),
            Field("ranksList", Kind::Reference),
            Method(
                "__setProp_rankName_clanSettingspanel_",
                __set_prop_rank_name_clan_settingspanel_,
            ),
            Method(
                "__setProp_ranksList_clanSettingspanel_",
                __set_prop_ranks_list_clan_settingspanel_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_rank_name_clan_settingspanel_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "rankName")?,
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

        u.set(u.get(this, "rankName")?, "actAsButton", Flag(false))?;
        u.set(u.get(this, "rankName")?, "defaultText", u.text(""))?;
        u.set(u.get(this, "rankName")?, "displayAsPassword", Flag(false))?;
        u.set(u.get(this, "rankName")?, "editable", Flag(true))?;
        u.set(u.get(this, "rankName")?, "enabled", Flag(true))?;
        u.set(u.get(this, "rankName")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "rankName")?, "focusable", Flag(true))?;
        u.set(u.get(this, "rankName")?, "maxChars", Number(15.0))?;
        u.set(u.get(this, "rankName")?, "text", u.text(""))?;
        u.set(u.get(this, "rankName")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "rankName")?,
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

    fn __set_prop_ranks_list_clan_settingspanel_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "ranksList")?,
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

        u.set(u.get(this, "ranksList")?, "enabled", Flag(true))?;
        u.set(u.get(this, "ranksList")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "ranksList")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "ranksList")?,
            "itemRendererName",
            u.text("BtnClanRank"),
        )?;
        u.set(
            u.get(this, "ranksList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "ranksList")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "ranksList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "ranksList")?, "rowHeight", Number(38.0))?;
        u.set(u.get(this, "ranksList")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "ranksList")?, "visible", Flag(true))?;
        u.set(u.get(this, "ranksList")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "ranksList")?,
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
        u.send(this, "__setProp_rankName_clanSettingspanel_", &[])?;
        u.send(this, "__setProp_ranksList_clanSettingspanel_", &[])?;
        Ok(Undefined)
    }
}
