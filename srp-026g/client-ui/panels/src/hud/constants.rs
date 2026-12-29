use super::*;

pub mod body_part_state {
    use super::*;
    pub const BODY_PART_STATE: Panel = Panel {
        name: "survarium.constants.BodyPartState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HEALTHY", Kind::Int),
            Field("CRITICAL", Kind::Int),
            Field("BROKEN", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CRITICAL", Number(1.0))?;
        u.set(this, "BROKEN", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod chat_channel {
    use super::*;
    pub const CHAT_CHANNEL: Panel = Panel {
        name: "survarium.constants.ChatChannel",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("GENERAL", Kind::Int),
            Field("SYSTEM", Kind::Int),
            Field("CLAN", Kind::Int),
            Field("PRIVATE", Kind::Int),
            Field("MATCH", Kind::Int),
            Field("TEAM_1", Kind::Int),
            Field("TEAM_2", Kind::Int),
            Field("SQUAD", Kind::Int),
            Field("CLAN_TEAM", Kind::Int),
            Field("ROOM", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GENERAL", Number(1.0))?;
        u.set(this, "SYSTEM", Number(2.0))?;
        u.set(this, "CLAN", Number(3.0))?;
        u.set(this, "PRIVATE", Number(4.0))?;
        u.set(this, "MATCH", Number(5.0))?;
        u.set(this, "TEAM_1", Number(6.0))?;
        u.set(this, "TEAM_2", Number(7.0))?;
        u.set(this, "SQUAD", Number(8.0))?;
        u.set(this, "CLAN_TEAM", Number(9.0))?;
        u.set(this, "ROOM", Number(10.0))?;
        Ok(Undefined)
    }
}

pub mod colors {
    use super::*;
    pub const COLORS: Panel = Panel {
        name: "survarium.constants.Colors",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GREEN", Kind::Uint),
            Field("RED", Kind::Uint),
            Field("YELLOW", Kind::Uint),
            Field("ORANGE", Kind::Uint),
            Field("WHITE", Kind::Uint),
            Field("SILVER", Kind::Uint),
            Field("GRAY", Kind::Uint),
            Field("SOFT_GRAY", Kind::Uint),
            Field("LIGHT_GRAY", Kind::Uint),
            Field("PRICE_REG", Kind::Uint),
            Field("EQUIPPED", Kind::Uint),
            Field("RANK_1", Kind::Uint),
            Field("RANK_2", Kind::Uint),
            Field("RANK_3", Kind::Uint),
            Field("GOLD", Kind::Uint),
            Field("REGULAR", Kind::Uint),
            Field("HIGHLIGHT", Kind::Uint),
            Field("NOT_READY", Kind::Uint),
            Field("READY", Kind::Uint),
            Field("HUD_BLUE", Kind::Uint),
            Field("SPEED_BOOST", Kind::Uint),
            Field("SPEED_BOOST_GLOW", Kind::Uint),
            Field("GREEN_DIFF", Kind::Uint),
            Field("RED_DIFF", Kind::Uint),
            Field("PLAYER", Kind::Uint),
            Field("SQUAD", Kind::Uint),
            Field("ENEMY", Kind::Uint),
            Field("OTHER_PLAYER", Kind::Uint),
            Field("GREEN_ST", Kind::String),
            Field("RED_ST", Kind::String),
            Field("YELLOW_ST", Kind::String),
            Field("WHITE_ST", Kind::String),
            Field("PLAYER_ST", Kind::String),
            Field("SQUAD_ST", Kind::String),
            Field("ENEMY_ST", Kind::String),
            Field("OTHER_PLAYER_ST", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GREEN", Number(11790999.0))?;
        u.set(this, "RED", Number(13582914.0))?;
        u.set(this, "YELLOW", Number(15852869.0))?;
        u.set(this, "ORANGE", Number(16763904.0))?;
        u.set(this, "WHITE", Number(16777215.0))?;
        u.set(this, "SILVER", Number(13162969.0))?;
        u.set(this, "GRAY", Number(5921629.0))?;
        u.set(this, "SOFT_GRAY", Number(8356742.0))?;
        u.set(this, "LIGHT_GRAY", Number(13421772.0))?;
        u.set(this, "PRICE_REG", Number(11252921.0))?;
        u.set(this, "EQUIPPED", Number(7971167.0))?;
        u.set(this, "RANK_1", Number(6131619.0))?;
        u.set(this, "RANK_2", Number(8301155.0))?;
        u.set(this, "RANK_3", Number(15709443.0))?;
        u.set(this, "GOLD", Number(15317048.0))?;
        u.set(this, "REGULAR", Number(10137262.0))?;
        u.set(this, "HIGHLIGHT", Number(16704178.0))?;
        u.set(this, "NOT_READY", Number(3619127.0))?;
        u.set(this, "READY", Number(7959153.0))?;
        u.set(this, "HUD_BLUE", Number(499157.0))?;
        u.set(this, "SPEED_BOOST", Number(10279150.0))?;
        u.set(this, "SPEED_BOOST_GLOW", u.get(this, "HUD_BLUE")?)?;
        u.set(this, "GREEN_DIFF", Number(8890390.0))?;
        u.set(this, "RED_DIFF", Number(9834254.0))?;
        u.set(this, "PLAYER", u.get(this, "YELLOW")?)?;
        u.set(this, "SQUAD", u.get(this, "GREEN")?)?;
        u.set(this, "ENEMY", u.get(this, "RED")?)?;
        u.set(this, "OTHER_PLAYER", u.get(this, "WHITE")?)?;
        u.set(this, "GREEN_ST", u.text("#b3ea97"))?;
        u.set(this, "RED_ST", u.text("#f4242"))?;
        u.set(this, "YELLOW_ST", u.text("#F1E545"))?;
        u.set(this, "WHITE_ST", u.text("#ffffff"))?;
        u.set(this, "PLAYER_ST", u.get(this, "YELLOW_ST")?)?;
        u.set(this, "SQUAD_ST", u.get(this, "GREEN_ST")?)?;
        u.set(this, "ENEMY_ST", u.get(this, "RED_ST")?)?;
        u.set(this, "OTHER_PLAYER_ST", u.get(this, "WHITE_ST")?)?;
        Ok(Undefined)
    }
}

pub mod combat_action {
    use super::*;
    pub const COMBAT_ACTION: Panel = Panel {
        name: "survarium.constants.CombatAction",
        base: "Object",
        interfaces: &[],
        shared: &[Field("KILL", Kind::Int), Field("SUICIDE", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KILL", Number(1.0))?;
        u.set(this, "SUICIDE", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod combat_log_team {
    use super::*;
    pub const COMBAT_LOG_TEAM: Panel = Panel {
        name: "survarium.constants.CombatLogTeam",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ALLY", Kind::Int),
            Field("ENEMY", Kind::Int),
            Field("SELF", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ENEMY", Number(1.0))?;
        u.set(this, "SELF", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod events {
    use super::*;
    pub const EVENTS: Panel = Panel {
        name: "survarium.constants.Events",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NEW_ITEMS_COUNT_CHANGED", Kind::String),
            Field("RENAME", Kind::String),
            Field("SKILL_UPDATE", Kind::String),
            Field("SHOW_ANTISKILLS", Kind::String),
            Field("HIDE_ANTISKILLS", Kind::String),
            Field("OPEN_MODIFIERS", Kind::String),
            Field("DROPED_IN", Kind::String),
            Field("DROP_IN", Kind::String),
            Field("SHOW_PLAYER_INFO", Kind::String),
            Field("PROFILE_SELECTED", Kind::String),
            Field("CRAFFT_ITEM", Kind::String),
            Field("SELL", Kind::String),
            Field("BUY", Kind::String),
            Field("SUBSYSTEM_USER_ACTIVATED", Kind::String),
            Field("SUBSYSTEM_USER_DEACTIVATED", Kind::String),
            Field("SUBSYSTEM_ACTIVATED", Kind::String),
            Field("SUBSYSTEM_DEACTIVATED", Kind::String),
            Field("SUBSYSTEM_ENABLED", Kind::String),
            Field("SUBSYSTEM_DISABLED", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "NEW_ITEMS_COUNT_CHANGED",
            u.text("newItemsCountChanged"),
        )?;
        u.set(this, "RENAME", u.text("rename"))?;
        u.set(this, "SKILL_UPDATE", u.text("skillUpdate"))?;
        u.set(this, "SHOW_ANTISKILLS", u.text("showAntiskills"))?;
        u.set(this, "HIDE_ANTISKILLS", u.text("hideAntiskills"))?;
        u.set(this, "OPEN_MODIFIERS", u.text("open_modifiers"))?;
        u.set(this, "DROPED_IN", u.text("dropedIn"))?;
        u.set(this, "DROP_IN", u.text("dropIn"))?;
        u.set(this, "SHOW_PLAYER_INFO", u.text("showPlayerInfo"))?;
        u.set(this, "PROFILE_SELECTED", u.text("profileSelected"))?;
        u.set(this, "CRAFFT_ITEM", u.text("craft_item"))?;
        u.set(this, "SELL", u.text("sell"))?;
        u.set(this, "BUY", u.text("buy"))?;
        u.set(
            this,
            "SUBSYSTEM_USER_ACTIVATED",
            u.text("subsystemUserActivated"),
        )?;
        u.set(
            this,
            "SUBSYSTEM_USER_DEACTIVATED",
            u.text("subsystemUserDeactivated"),
        )?;
        u.set(this, "SUBSYSTEM_ACTIVATED", u.text("subsystemActivated"))?;
        u.set(
            this,
            "SUBSYSTEM_DEACTIVATED",
            u.text("subsystemDeactivated"),
        )?;
        u.set(this, "SUBSYSTEM_ENABLED", u.text("subsystemEnabled"))?;
        u.set(this, "SUBSYSTEM_DISABLED", u.text("subsystemDisabled"))?;
        Ok(Undefined)
    }
}

pub mod faction {
    use super::*;
    pub const FACTION: Panel = Panel {
        name: "survarium.constants.Faction",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ANY", Kind::Int),
            Field("NONE", Kind::Int),
            Field("SCAVENGERS", Kind::Int),
            Field("BLACK_MARKET", Kind::Int),
            Field("RENAISSANCE", Kind::Int),
            Field("BORDER", Kind::Int),
            Field("SCIENTISTS", Kind::Int),
            Field("MERCENARIES", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ANY", Number(-1.0))?;
        u.set(this, "SCAVENGERS", Number(1.0))?;
        u.set(this, "BLACK_MARKET", Number(2.0))?;
        u.set(this, "RENAISSANCE", Number(3.0))?;
        u.set(this, "BORDER", Number(4.0))?;
        u.set(this, "SCIENTISTS", Number(5.0))?;
        u.set(this, "MERCENARIES", Number(6.0))?;
        Ok(Undefined)
    }
}

pub mod item_category {
    use super::*;
    pub const ITEM_CATEGORY: Panel = Panel {
        name: "survarium.constants.ItemCategory",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HELMETS", Kind::Int),
            Field("MASKS", Kind::Int),
            Field("BODY_ARMOR", Kind::Int),
            Field("RIGS", Kind::Int),
            Field("PANTS", Kind::Int),
            Field("GLOVES", Kind::Int),
            Field("BOOTS", Kind::Int),
            Field("ASSAULT_RIFLES", Kind::Int),
            Field("ASSAULT_RIFLE_AMMO", Kind::Int),
            Field("MEDKITS", Kind::Int),
            Field("BOOBY_TRAPS", Kind::Int),
            Field("ARTEFACTS", Kind::Int),
            Field("SNIPER_RIFLES", Kind::Int),
            Field("SHOTGUNS", Kind::Int),
            Field("SUBMACHINE_GUNS", Kind::Int),
            Field("MACHINE_GUNS", Kind::Int),
            Field("PISTOLS", Kind::Int),
            Field("SNIPER_RIFLE_AMMO", Kind::Int),
            Field("SHOTGUN_AMMO", Kind::Int),
            Field("PISTOL_AMMO", Kind::Int),
            Field("MACHINE_GUN_AMMO", Kind::Int),
            Field("SCOPES", Kind::Int),
            Field("GRENADES", Kind::Int),
            Field("CAMOUFLAGES", Kind::Int),
            Field("DECALS", Kind::Int),
            Field("VOUCHERS", Kind::Int),
            Field("GENERIC_MONEY", Kind::Int),
            Field("PREMIUM_MONEY", Kind::Int),
            Field("BUNDLE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HELMETS", Number(1.0))?;
        u.set(this, "MASKS", Number(2.0))?;
        u.set(this, "BODY_ARMOR", Number(3.0))?;
        u.set(this, "RIGS", Number(4.0))?;
        u.set(this, "PANTS", Number(5.0))?;
        u.set(this, "GLOVES", Number(6.0))?;
        u.set(this, "BOOTS", Number(7.0))?;
        u.set(this, "ASSAULT_RIFLES", Number(8.0))?;
        u.set(this, "ASSAULT_RIFLE_AMMO", Number(9.0))?;
        u.set(this, "MEDKITS", Number(10.0))?;
        u.set(this, "BOOBY_TRAPS", Number(11.0))?;
        u.set(this, "ARTEFACTS", Number(12.0))?;
        u.set(this, "SNIPER_RIFLES", Number(13.0))?;
        u.set(this, "SHOTGUNS", Number(14.0))?;
        u.set(this, "SUBMACHINE_GUNS", Number(15.0))?;
        u.set(this, "MACHINE_GUNS", Number(16.0))?;
        u.set(this, "PISTOLS", Number(17.0))?;
        u.set(this, "SNIPER_RIFLE_AMMO", Number(18.0))?;
        u.set(this, "SHOTGUN_AMMO", Number(19.0))?;
        u.set(this, "PISTOL_AMMO", Number(20.0))?;
        u.set(this, "MACHINE_GUN_AMMO", Number(21.0))?;
        u.set(this, "SCOPES", Number(22.0))?;
        u.set(this, "GRENADES", Number(24.0))?;
        u.set(this, "CAMOUFLAGES", Number(25.0))?;
        u.set(this, "DECALS", Number(26.0))?;
        u.set(this, "VOUCHERS", Number(27.0))?;
        u.set(this, "GENERIC_MONEY", Number(28.0))?;
        u.set(this, "PREMIUM_MONEY", Number(29.0))?;
        u.set(this, "BUNDLE", Number(100.0))?;
        Ok(Undefined)
    }
}

pub mod key_code {
    use super::*;
    pub const KEY_CODE: Panel = Panel {
        name: "survarium.constants.KeyCode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("CHAT_SUBMIT", Kind::Int),
            Field("LEFT_SHIFT", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CHAT_SUBMIT", Number(150.0))?;
        u.set(this, "LEFT_SHIFT", Number(160.0))?;
        Ok(Undefined)
    }
}

pub mod minimap_position {
    use super::*;
    pub const MINIMAP_POSITION: Panel = Panel {
        name: "survarium.constants.MinimapPosition",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("TOP", Kind::Int),
            Field("BOTTOM", Kind::Int),
            Field("HIDDEN", Kind::Int),
            Method("parse", parse),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(
            if (u.equals(value, u.get(this, "TOP")?)) || (u.equals(value, u.get(this, "HIDDEN")?)) {
                Number(f64::from(u.int(value)))
            } else {
                u.get(this, "BOTTOM")?
            },
        ))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BOTTOM", Number(1.0))?;
        u.set(this, "HIDDEN", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod modification_state {
    use super::*;
    pub const MODIFICATION_STATE: Panel = Panel {
        name: "survarium.constants.ModificationState",
        base: "Object",
        interfaces: &[],
        shared: &[Field("MODIFICATION", Kind::Int), Field("DEFECT", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DEFECT", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod profile_state {
    use super::*;
    pub const PROFILE_STATE: Panel = Panel {
        name: "survarium.constants.ProfileState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("COMPLETE", Kind::Int),
            Field("INCOMPLETE", Kind::Int),
            Field("PREMIUM_ONLY", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INCOMPLETE", Number(1.0))?;
        u.set(this, "PREMIUM_ONLY", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod quick_slot_size {
    use super::*;
    pub const QUICK_SLOT_SIZE: Panel = Panel {
        name: "survarium.constants.QuickSlotSize",
        base: "Object",
        interfaces: &[],
        shared: &[Field("HALF", Kind::Int), Field("WHOLE", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HALF", Number(1.0))?;
        u.set(this, "WHOLE", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod super_category {
    use super::*;
    pub const SUPER_CATEGORY: Panel = Panel {
        name: "survarium.constants.SuperCategory",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ALL", Kind::Int),
            Field("EQUIPMENT", Kind::Int),
            Field("WEAPONS", Kind::Int),
            Field("AMMO", Kind::Int),
            Field("ITEMS", Kind::Int),
            Field("UPGRADES", Kind::Int),
            Field("NO_FOCUS", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "EQUIPMENT", Number(1.0))?;
        u.set(this, "WEAPONS", Number(2.0))?;
        u.set(this, "AMMO", Number(3.0))?;
        u.set(this, "ITEMS", Number(4.0))?;
        u.set(this, "UPGRADES", Number(5.0))?;
        u.set(this, "NO_FOCUS", Number(-1.0))?;
        Ok(Undefined)
    }
}

pub mod team {
    use super::*;
    pub const TEAM: Panel = Panel {
        name: "survarium.constants.Team",
        base: "Object",
        interfaces: &[],
        shared: &[Field("FIRST", Kind::Int), Field("SECOND", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SECOND", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod voucher_type {
    use super::*;
    pub const VOUCHER_TYPE: Panel = Panel {
        name: "survarium.constants.VoucherType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("RENAME", Kind::Int),
            Field("DROP_CARD", Kind::Int),
            Field("REPAIR", Kind::Int),
            Field("PREMIUM", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DROP_CARD", Number(1.0))?;
        u.set(this, "REPAIR", Number(2.0))?;
        u.set(this, "PREMIUM", Number(3.0))?;
        Ok(Undefined)
    }
}
