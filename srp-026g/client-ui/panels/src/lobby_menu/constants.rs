use super::*;

pub mod ammo_view {
    use super::*;
    pub const AMMO_VIEW: Panel = Panel {
        name: "survarium.constants.AmmoView",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("USE_PAPERDOLL_SELECTION", Kind::Int),
            Field("PRIMARY", Kind::Int),
            Field("SECONDARY", Kind::Int),
            Field("ALL", Kind::Int),
            Field("SLOTS_PER_WEAPON", Kind::Int),
            Field("SLOTS", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "USE_PAPERDOLL_SELECTION", Number(-2.0))?;
        u.set(this, "SECONDARY", Number(1.0))?;
        u.set(this, "ALL", Number(4.0))?;
        u.set(this, "SLOTS_PER_WEAPON", Number(3.0))?;
        u.set(this, "SLOTS", Number(6.0))?;
        Ok(Undefined)
    }
}

pub mod bonus_group {
    use super::*;
    pub const BONUS_GROUP: Panel = Panel {
        name: "survarium.constants.BonusGroup",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("AMMO_BAGS", Kind::Int),
            Field("DAMAGE", Kind::Int),
            Field("ACCURACY", Kind::Int),
            Field("HANDLING", Kind::Int),
            Field("DISTANCE", Kind::Int),
            Field("ARMOR", Kind::Int),
            Field("SPEED", Kind::Int),
            Field("REGEN", Kind::Int),
            Field("WEIGHT", Kind::Int),
            Field("ARTIFACTS", Kind::Int),
            Field("DEVICES", Kind::Int),
            Field("BOOSTERS", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DAMAGE", Number(1.0))?;
        u.set(this, "ACCURACY", Number(2.0))?;
        u.set(this, "HANDLING", Number(3.0))?;
        u.set(this, "DISTANCE", Number(4.0))?;
        u.set(this, "ARMOR", Number(5.0))?;
        u.set(this, "SPEED", Number(6.0))?;
        u.set(this, "REGEN", Number(7.0))?;
        u.set(this, "WEIGHT", Number(8.0))?;
        u.set(this, "ARTIFACTS", Number(9.0))?;
        u.set(this, "DEVICES", Number(10.0))?;
        u.set(this, "BOOSTERS", Number(11.0))?;
        Ok(Undefined)
    }
}

pub mod buy_origin {
    use super::*;
    pub const BUY_ORIGIN: Panel = Panel {
        name: "survarium.constants.BuyOrigin",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SHOP", Kind::Reference),
            Field("OWN", Kind::Reference),
            Field("UPGRADE", Kind::Reference),
        ],
        instance: &[Field("_name", Kind::String), Method("toString", to_string)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_name")?, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "SHOP",
            u.construct(u.class("survarium.constants.BuyOrigin")?, &[u.text("shop")])?,
        )?;
        u.set(
            this,
            "OWN",
            u.construct(u.class("survarium.constants.BuyOrigin")?, &[u.text("own")])?,
        )?;
        u.set(
            this,
            "UPGRADE",
            u.construct(
                u.class("survarium.constants.BuyOrigin")?,
                &[u.text("upgrade")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_name", name)?;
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
            Field("GENERAL_KEPT", Kind::Int),
            Field("ROOM_KEPT", Kind::Int),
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
        u.set(this, "GENERAL_KEPT", Number(11.0))?;
        u.set(this, "ROOM_KEPT", Number(12.0))?;
        Ok(Undefined)
    }
}

pub mod chat_tab {
    use super::*;
    pub const CHAT_TAB: Panel = Panel {
        name: "survarium.constants.ChatTab",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SQUAD", Kind::Uint),
            Field("GENERAL", Kind::Uint),
            Field("CLAN", Kind::Uint),
            Field("MATCH", Kind::Uint),
            Field("TEAM", Kind::Uint),
            Field("CLAN_TEAM", Kind::Uint),
            Field("ROOM", Kind::Uint),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GENERAL", Number(1.0))?;
        u.set(this, "CLAN", Number(2.0))?;
        u.set(this, "MATCH", Number(3.0))?;
        u.set(this, "TEAM", Number(4.0))?;
        u.set(this, "CLAN_TEAM", Number(5.0))?;
        u.set(this, "ROOM", Number(1000000.0))?;
        Ok(Undefined)
    }
}

pub mod claim_reason {
    use super::*;
    pub const CLAIM_REASON: Panel = Panel {
        name: "survarium.constants.ClaimReason",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("BOT_OR_CHEATER", Kind::Int),
            Field("SWEARING", Kind::Int),
            Field("NON_SPORT_BEHAVIOR", Kind::Int),
            Field("ACCOUNT_TRADING", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BOT_OR_CHEATER", Number(1.0))?;
        u.set(this, "SWEARING", Number(2.0))?;
        u.set(this, "NON_SPORT_BEHAVIOR", Number(3.0))?;
        u.set(this, "ACCOUNT_TRADING", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod clan_state {
    use super::*;
    pub const CLAN_STATE: Panel = Panel {
        name: "survarium.constants.ClanState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("RESERVE", Kind::Int),
            Field("REGISTRATION", Kind::Int),
            Field("INVITED", Kind::Int),
            Field("OVERVIEW", Kind::Int),
            Field("MANAGE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "REGISTRATION", Number(1.0))?;
        u.set(this, "INVITED", Number(2.0))?;
        u.set(this, "OVERVIEW", Number(3.0))?;
        u.set(this, "MANAGE", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod clan_team_role {
    use super::*;
    pub const CLAN_TEAM_ROLE: Panel = Panel {
        name: "survarium.constants.ClanTeamRole",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SEPARATOR", Kind::Int),
            Field("COMMANDER", Kind::Int),
            Field("SOLDIER", Kind::Int),
            Field("RESERVE", Kind::Int),
            Field("INVITES", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SEPARATOR", Number(-1.0))?;
        u.set(this, "SOLDIER", Number(1.0))?;
        u.set(this, "RESERVE", Number(2.0))?;
        u.set(this, "INVITES", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod comment_kind {
    use super::*;
    pub const COMMENT_KIND: Panel = Panel {
        name: "survarium.constants.CommentKind",
        base: "Object",
        interfaces: &[],
        shared: &[Field("CLAIM", Kind::Int), Field("COMPLIMENT", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CLAIM", Number(1.0))?;
        u.set(this, "COMPLIMENT", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod compliment {
    use super::*;
    pub const COMPLIMENT: Panel = Panel {
        name: "survarium.constants.Compliment",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FRIENDLY_USER", Kind::Int),
            Field("GOOD_PLAYER", Kind::Int),
            Field("BORN_LEADER", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FRIENDLY_USER", Number(1.0))?;
        u.set(this, "GOOD_PLAYER", Number(2.0))?;
        u.set(this, "BORN_LEADER", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod cosmetic_slot {
    use super::*;
    pub const COSMETIC_SLOT: Panel = Panel {
        name: "survarium.constants.CosmeticSlot",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("DECAL_1", Kind::Int),
            Field("DECAL_2", Kind::Int),
            Field("DECAL_3", Kind::Int),
            Field("CAMOUFLAGE", Kind::Int),
            Field("MUZZLE", Kind::Int),
            Field("GRIP", Kind::Int),
            Field("SECOND_SIGHT", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DECAL_2", Number(1.0))?;
        u.set(this, "DECAL_3", Number(2.0))?;
        u.set(this, "CAMOUFLAGE", Number(3.0))?;
        u.set(this, "MUZZLE", Number(4.0))?;
        u.set(this, "GRIP", Number(5.0))?;
        u.set(this, "SECOND_SIGHT", Number(6.0))?;
        Ok(Undefined)
    }
}

pub mod craft_result {
    use super::*;
    pub const CRAFT_RESULT: Panel = Panel {
        name: "survarium.constants.CraftResult",
        base: "Object",
        interfaces: &[],
        shared: &[Field("FAILED", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FAILED", Number(-2.0))?;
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
            Field("ITEM_RENAME", Kind::String),
            Field("SKILL_UPDATE", Kind::String),
            Field("SKILL_TAKE_BACK", Kind::String),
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
            Field("TUTORIAL_COMPLETE", Kind::String),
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
        u.set(this, "ITEM_RENAME", u.text("itemRename"))?;
        u.set(this, "SKILL_UPDATE", u.text("skillUpdate"))?;
        u.set(this, "SKILL_TAKE_BACK", u.text("skillTakeBack"))?;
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
        u.set(this, "TUTORIAL_COMPLETE", u.text("tutorialComplete"))?;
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
            Field("TRADING_FACTIONS", Kind::Int),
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
        u.set(this, "TRADING_FACTIONS", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod friend_status {
    use super::*;
    pub const FRIEND_STATUS: Panel = Panel {
        name: "survarium.constants.FriendStatus",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SEPARATOR", Kind::Int),
            Field("LOBBY", Kind::Int),
            Field("IN_GAME", Kind::Int),
            Field("OFFLINE", Kind::Int),
            Field("AWAY", Kind::Int),
            Field("INVITE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SEPARATOR", Number(-1.0))?;
        u.set(this, "IN_GAME", Number(1.0))?;
        u.set(this, "OFFLINE", Number(2.0))?;
        u.set(this, "AWAY", Number(3.0))?;
        u.set(this, "INVITE", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod game_mode {
    use super::*;
    pub const GAME_MODE: Panel = Panel {
        name: "survarium.constants.GameMode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GATHER_VICTORY_ITEMS", Kind::Int),
            Field("VICTORY_ITEMS_SPAWN", Kind::Int),
            Field("TEAM_DEATHMATCH", Kind::Int),
            Field("RESEARCH", Kind::Int),
            Field("BLACKOUT", Kind::Int),
            Field("FACTION_WARS", Kind::Int),
            Field("FREE_FOR_ALL", Kind::Int),
            Field("FREEZE_TAG", Kind::Int),
            Field("ARTEFACT_HUNT", Kind::Int),
            Field("CATCH_THE_BATTERY", Kind::Int),
            Field("ARMS_RACE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GATHER_VICTORY_ITEMS", Number(2.0))?;
        u.set(this, "VICTORY_ITEMS_SPAWN", Number(3.0))?;
        u.set(this, "TEAM_DEATHMATCH", Number(4.0))?;
        u.set(this, "RESEARCH", Number(5.0))?;
        u.set(this, "BLACKOUT", Number(6.0))?;
        u.set(this, "FACTION_WARS", Number(21.0))?;
        u.set(this, "FREE_FOR_ALL", Number(8.0))?;
        u.set(this, "FREEZE_TAG", Number(12.0))?;
        u.set(this, "ARTEFACT_HUNT", Number(13.0))?;
        u.set(this, "CATCH_THE_BATTERY", Number(19.0))?;
        u.set(this, "ARMS_RACE", Number(20.0))?;
        Ok(Undefined)
    }
}

pub mod important_message_answer {
    use super::*;
    pub const IMPORTANT_MESSAGE_ANSWER: Panel = Panel {
        name: "survarium.constants.ImportantMessageAnswer",
        base: "Object",
        interfaces: &[],
        shared: &[Field("ACCEPT", Kind::Int), Field("DECLINE", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DECLINE", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod important_message_type {
    use super::*;
    pub const IMPORTANT_MESSAGE_TYPE: Panel = Panel {
        name: "survarium.constants.ImportantMessageType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FRIEND_REQUEST", Kind::Int),
            Field("SQUAD_INVITE", Kind::Int),
            Field("REPUTATION_LEVEL", Kind::Int),
            Field("CLAN_INVITE", Kind::Int),
            Field("CLAN_TEAM_INVITE", Kind::Int),
            Field("REFERRAL_REWARD", Kind::Int),
            Field("SKILL_POINT_REWARD", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SQUAD_INVITE", Number(1.0))?;
        u.set(this, "REPUTATION_LEVEL", Number(2.0))?;
        u.set(this, "CLAN_INVITE", Number(3.0))?;
        u.set(this, "CLAN_TEAM_INVITE", Number(4.0))?;
        u.set(this, "REFERRAL_REWARD", Number(6.0))?;
        u.set(this, "SKILL_POINT_REWARD", Number(8.0))?;
        Ok(Undefined)
    }
}

pub mod inventory_tab {
    use super::*;
    pub const INVENTORY_TAB: Panel = Panel {
        name: "survarium.constants.InventoryTab",
        base: "Object",
        interfaces: &[],
        shared: &[Field("SHOP", Kind::Int), Field("INVENTORY", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INVENTORY", Number(1.0))?;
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
            Field("MUZZLE_DEVICES", Kind::Int),
            Field("GRIPS", Kind::Int),
            Field("OTHER_ATTACHMENTS", Kind::Int),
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
        u.set(this, "MUZZLE_DEVICES", Number(101.0))?;
        u.set(this, "GRIPS", Number(102.0))?;
        u.set(this, "OTHER_ATTACHMENTS", Number(103.0))?;
        Ok(Undefined)
    }
}

pub mod item_condition {
    use super::*;
    pub const ITEM_CONDITION: Panel = Panel {
        name: "survarium.constants.ItemCondition",
        base: "Object",
        interfaces: &[],
        shared: &[Field("FULL", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FULL", Number(100.0))?;
        Ok(Undefined)
    }
}

pub mod item_price {
    use super::*;
    pub const ITEM_PRICE: Panel = Panel {
        name: "survarium.constants.ItemPrice",
        base: "Object",
        interfaces: &[],
        shared: &[Field("SELL_DIVISOR", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SELL_DIVISOR", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod item_rank {
    use super::*;
    pub const ITEM_RANK: Panel = Panel {
        name: "survarium.constants.ItemRank",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ONE", Kind::Int),
            Field("TWO", Kind::Int),
            Field("MAX", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ONE", Number(1.0))?;
        u.set(this, "TWO", Number(2.0))?;
        u.set(this, "MAX", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod join_hold {
    use super::*;
    pub const JOIN_HOLD: Panel = Panel {
        name: "survarium.constants.JoinHold",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("JOINING", Kind::Int),
            Field("LOADING", Kind::Int),
            Field("LAST_SECONDS", Kind::Int),
            Field("FULL", Kind::Int),
            Field("MAINTENANCE", Kind::Int),
            Field("ENDING", Kind::Int),
            Field("PLAYER_LIMIT", Kind::Int),
            Field("NO_WORLD", Kind::Int),
            Field("RACE_LATE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "JOINING", Number(1.0))?;
        u.set(this, "LOADING", Number(2.0))?;
        u.set(this, "LAST_SECONDS", Number(3.0))?;
        u.set(this, "FULL", Number(4.0))?;
        u.set(this, "MAINTENANCE", Number(5.0))?;
        u.set(this, "ENDING", Number(6.0))?;
        u.set(this, "PLAYER_LIMIT", Number(7.0))?;
        u.set(this, "NO_WORLD", Number(8.0))?;
        u.set(this, "RACE_LATE", Number(9.0))?;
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
            Field("LEFT_CONTROL", Kind::Int),
            Field("RIGHT_CONTROL", Kind::Int),
            Field("LEFT_ALT", Kind::Int),
            Field("RIGHT_ALT", Kind::Int),
            Field("F", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CHAT_SUBMIT", Number(150.0))?;
        u.set(this, "LEFT_SHIFT", Number(160.0))?;
        u.set(this, "LEFT_CONTROL", Number(162.0))?;
        u.set(this, "RIGHT_CONTROL", Number(163.0))?;
        u.set(this, "LEFT_ALT", Number(164.0))?;
        u.set(this, "RIGHT_ALT", Number(165.0))?;
        u.set(this, "F", Number(70.0))?;
        Ok(Undefined)
    }
}

pub mod match_join_code {
    use super::*;
    pub const MATCH_JOIN_CODE: Panel = Panel {
        name: "survarium.constants.MatchJoinCode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("MAY_JOIN", Kind::Int),
            Field("BALANCED", Kind::Int),
            Field("NO_PLACE", Kind::Int),
            Field("ANOTHER_JOINING", Kind::Int),
            Field("NOT_IN_PLAY", Kind::Int),
            Field("ENDS_SOON", Kind::Int),
            Field("NO_LATE_JOIN", Kind::Int),
            Field("IN_MATCH", Kind::Int),
            Field("IN_SQUAD", Kind::Int),
            Field("OUTDATED", Kind::Int),
            Field("PLAYED_BEFORE", Kind::Int),
            Field("MAINTENANCE", Kind::Int),
            Field("QUEUED", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MAY_JOIN", Number(1.0))?;
        u.set(this, "BALANCED", Number(2.0))?;
        u.set(this, "NO_PLACE", Number(3.0))?;
        u.set(this, "ANOTHER_JOINING", Number(4.0))?;
        u.set(this, "NOT_IN_PLAY", Number(5.0))?;
        u.set(this, "ENDS_SOON", Number(6.0))?;
        u.set(this, "NO_LATE_JOIN", Number(7.0))?;
        u.set(this, "IN_MATCH", Number(8.0))?;
        u.set(this, "IN_SQUAD", Number(9.0))?;
        u.set(this, "OUTDATED", Number(10.0))?;
        u.set(this, "PLAYED_BEFORE", Number(11.0))?;
        u.set(this, "MAINTENANCE", Number(12.0))?;
        u.set(this, "QUEUED", Number(13.0))?;
        Ok(Undefined)
    }
}

pub mod match_making_state {
    use super::*;
    pub const MATCH_MAKING_STATE: Panel = Panel {
        name: "survarium.constants.MatchMakingState",
        base: "Object",
        interfaces: &[],
        shared: &[Field("IDLE", Kind::Int), Field("SEARCHING", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SEARCHING", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod match_phase {
    use super::*;
    pub const MATCH_PHASE: Panel = Panel {
        name: "survarium.constants.MatchPhase",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GATHERING", Kind::Int),
            Field("COUNTDOWN", Kind::Int),
            Field("PLAYING", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COUNTDOWN", Number(1.0))?;
        u.set(this, "PLAYING", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod match_result {
    use super::*;
    pub const MATCH_RESULT: Panel = Panel {
        name: "survarium.constants.MatchResult",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("DEFEAT", Kind::Int),
            Field("DEFEAT_MAX", Kind::Int),
            Field("VICTORY", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DEFEAT_MAX", Number(2.0))?;
        u.set(this, "VICTORY", Number(5.0))?;
        Ok(Undefined)
    }
}

pub mod message_id {
    use super::*;
    pub const MESSAGE_ID: Panel = Panel {
        name: "survarium.constants.MessageId",
        base: "Object",
        interfaces: &[],
        shared: &[Field("AUTO", Kind::Int), Field("RANK_UNLOCK", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RANK_UNLOCK", Number(100.0))?;
        Ok(Undefined)
    }
}

pub const MODIFICATION_STATE: Panel = Panel {
    name: "survarium.constants.ModificationState",
    base: "Object",
    interfaces: &[],
    shared: &[Field("MODIFICATION", Kind::Int)],
    instance: &[],
    start: None,
    create: None,
};

pub const MONEY_TYPE: Panel = Panel {
    name: "survarium.constants.MoneyType",
    base: "Object",
    interfaces: &[],
    shared: &[Field("REGULAR", Kind::Int)],
    instance: &[],
    start: None,
    create: None,
};

pub mod notification_type {
    use super::*;
    pub const NOTIFICATION_TYPE: Panel = Panel {
        name: "survarium.constants.NotificationType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PLAIN", Kind::Int),
            Field("QUEST", Kind::Int),
            Field("INVITED_REWARD", Kind::Int),
            Field("MATCH", Kind::Int),
            Field("FACTION_RANK", Kind::Int),
            Field("PLAYER_RANK", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "QUEST", Number(1.0))?;
        u.set(this, "INVITED_REWARD", Number(2.0))?;
        u.set(this, "MATCH", Number(3.0))?;
        u.set(this, "FACTION_RANK", Number(8.0))?;
        u.set(this, "PLAYER_RANK", Number(9.0))?;
        Ok(Undefined)
    }
}

pub mod play_button_state {
    use super::*;
    pub const PLAY_BUTTON_STATE: Panel = Panel {
        name: "survarium.constants.PlayButtonState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PLAY", Kind::Int),
            Field("LEAVE", Kind::Int),
            Field("READY", Kind::Int),
            Field("NOT_READY", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "LEAVE", Number(1.0))?;
        u.set(this, "READY", Number(2.0))?;
        u.set(this, "NOT_READY", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod player_modifier {
    use super::*;
    pub const PLAYER_MODIFIER: Panel = Panel {
        name: "survarium.constants.PlayerModifier",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("DISPERSION", Kind::Int),
            Field("HEALTH_REGENERATION_SPEED", Kind::Int),
            Field("STAMINA_REGENERATION_SPEED", Kind::Int),
            Field("REGENERATION_LIMIT", Kind::Int),
            Field("REGENERATION_DELAY", Kind::Int),
            Field("DEVICE_DAMAGE", Kind::Int),
            Field("SPLASH_RADIUS", Kind::Int),
            Field("RELOAD_SPEED", Kind::Int),
            Field("RECOIL", Kind::Int),
            Field("CHAMBER_A_ROUND", Kind::Int),
            Field("CHANGE_WEAPON_SPEED", Kind::Int),
            Field("GRENADE_THROW_POWER", Kind::Int),
            Field("DRUG_USING_TIME", Kind::Int),
            Field("ARTEFACT_RANKS", Kind::Int),
            Field("MEDICAL_RANKS", Kind::Int),
            Field("TECHNICAL_RANKS", Kind::Int),
            Field("COMBO_RANKS", Kind::Int),
            Field("AIM_TIME", Kind::Int),
            Field("DISPERSION_FROM_HIP", Kind::Int),
            Field("DRUG_AMOUNT", Kind::Int),
            Field("DRUG_HIT_COEFF", Kind::Int),
            Field("BEAR_ARMS", Kind::Int),
            Field("BY_ARMOUR_PROPERTY", Kind::Reference),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HEALTH_REGENERATION_SPEED", Number(2.0))?;
        u.set(this, "STAMINA_REGENERATION_SPEED", Number(3.0))?;
        u.set(this, "REGENERATION_LIMIT", Number(9.0))?;
        u.set(this, "REGENERATION_DELAY", Number(10.0))?;
        u.set(this, "DEVICE_DAMAGE", Number(11.0))?;
        u.set(this, "SPLASH_RADIUS", Number(12.0))?;
        u.set(this, "RELOAD_SPEED", Number(13.0))?;
        u.set(this, "RECOIL", Number(18.0))?;
        u.set(this, "CHAMBER_A_ROUND", Number(21.0))?;
        u.set(this, "CHANGE_WEAPON_SPEED", Number(22.0))?;
        u.set(this, "GRENADE_THROW_POWER", Number(27.0))?;
        u.set(this, "DRUG_USING_TIME", Number(33.0))?;
        u.set(this, "ARTEFACT_RANKS", Number(40.0))?;
        u.set(this, "MEDICAL_RANKS", Number(43.0))?;
        u.set(this, "TECHNICAL_RANKS", Number(47.0))?;
        u.set(this, "COMBO_RANKS", Number(45.0))?;
        u.set(this, "AIM_TIME", Number(49.0))?;
        u.set(this, "DISPERSION_FROM_HIP", Number(56.0))?;
        u.set(this, "DRUG_AMOUNT", Number(57.0))?;
        u.set(this, "DRUG_HIT_COEFF", Number(58.0))?;
        u.set(this, "BEAR_ARMS", Number(62.0))?;
        u.set(
            this,
            "BY_ARMOUR_PROPERTY",
            u.record(&[
                ("101", u.get(this, "DISPERSION")?),
                ("102", u.get(this, "AIM_TIME")?),
                ("114", u.get(this, "RELOAD_SPEED")?),
                ("115", u.get(this, "RECOIL")?),
                ("191", u.get(this, "CHAMBER_A_ROUND")?),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod profile_slot {
    use super::*;
    pub const PROFILE_SLOT: Panel = Panel {
        name: "survarium.constants.ProfileSlot",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HEAD", Kind::Int),
            Field("MASK", Kind::Int),
            Field("BODY", Kind::Int),
            Field("BACK", Kind::Int),
            Field("LEGS", Kind::Int),
            Field("ARMS", Kind::Int),
            Field("FOOT", Kind::Int),
            Field("WEAPON_1", Kind::Int),
            Field("WEAPON_1_AMMO_1", Kind::Int),
            Field("WEAPON_1_AMMO_2", Kind::Int),
            Field("WEAPON_2", Kind::Int),
            Field("WEAPON_2_AMMO_1", Kind::Int),
            Field("WEAPON_2_AMMO_2", Kind::Int),
            Field("QUICK_1", Kind::Int),
            Field("QUICK_2", Kind::Int),
            Field("QUICK_3", Kind::Int),
            Field("QUICK_4", Kind::Int),
            Field("QUICK_5", Kind::Int),
            Field("QUICK_6", Kind::Int),
            Field("AMMO_5", Kind::Int),
            Field("AMMO_6", Kind::Int),
            Field("AMMO_7", Kind::Int),
            Field("AMMO_8", Kind::Int),
            Field("NONE", Kind::Int),
            Field("MAX_POCKETS", Kind::Int),
            Field("QUICK_POSITIONS", Kind::Int),
            Method("pocketCount", pocket_count),
            Method("artifactCount", artifact_count),
            Method("isPocket", is_pocket),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn pocket_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let count = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[u.get(this, "QUICK_POSITIONS")?, count],
                )?,
            ],
        )?))))
    }

    fn artifact_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let before = Number(f64::from(u.int(Value::arg(args, 0))));
        let artifacts = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(u.get(this, "QUICK_POSITIONS")?))
                                - (u.number(u.send(
                                    u.class("Math")?,
                                    "min",
                                    &[u.get(this, "QUICK_POSITIONS")?, before],
                                )?)),
                        ),
                        artifacts,
                    ],
                )?,
            ],
        )?))))
    }

    fn is_pocket(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = Flag(u.compare(slot, u.get(this, "QUICK_1")?, Comparison::GreaterEqual));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(slot, u.get(this, "QUICK_6")?, Comparison::LessEqual))
            }
        })))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MASK", Number(1.0))?;
        u.set(this, "BODY", Number(2.0))?;
        u.set(this, "BACK", Number(3.0))?;
        u.set(this, "LEGS", Number(4.0))?;
        u.set(this, "ARMS", Number(5.0))?;
        u.set(this, "FOOT", Number(6.0))?;
        u.set(this, "WEAPON_1", Number(7.0))?;
        u.set(this, "WEAPON_1_AMMO_1", Number(8.0))?;
        u.set(this, "WEAPON_1_AMMO_2", Number(9.0))?;
        u.set(this, "WEAPON_2", Number(10.0))?;
        u.set(this, "WEAPON_2_AMMO_1", Number(11.0))?;
        u.set(this, "WEAPON_2_AMMO_2", Number(12.0))?;
        u.set(this, "QUICK_1", Number(13.0))?;
        u.set(this, "QUICK_2", Number(14.0))?;
        u.set(this, "QUICK_3", Number(15.0))?;
        u.set(this, "QUICK_4", Number(16.0))?;
        u.set(this, "QUICK_5", Number(17.0))?;
        u.set(this, "QUICK_6", Number(18.0))?;
        u.set(this, "AMMO_5", Number(19.0))?;
        u.set(this, "AMMO_6", Number(20.0))?;
        u.set(this, "AMMO_7", Number(21.0))?;
        u.set(this, "AMMO_8", Number(22.0))?;
        u.set(this, "NONE", Number(999.0))?;
        u.set(this, "MAX_POCKETS", Number(6.0))?;
        u.set(this, "QUICK_POSITIONS", Number(6.0))?;
        Ok(Undefined)
    }
}

pub mod profile_state {
    use super::*;
    pub const PROFILE_STATE: Panel = Panel {
        name: "survarium.constants.ProfileState",
        base: "Object",
        interfaces: &[],
        shared: &[Field("COMPLETE", Kind::Int), Field("INCOMPLETE", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INCOMPLETE", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod quest_status {
    use super::*;
    pub const QUEST_STATUS: Panel = Panel {
        name: "survarium.constants.QuestStatus",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("OFFERED", Kind::Int),
            Field("STATUS_1", Kind::Int),
            Field("COMPLETED", Kind::Int),
            Field("FAILED", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "STATUS_1", Number(1.0))?;
        u.set(this, "COMPLETED", Number(2.0))?;
        u.set(this, "FAILED", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod quick_slot_size {
    use super::*;
    pub const QUICK_SLOT_SIZE: Panel = Panel {
        name: "survarium.constants.QuickSlotSize",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HALF", Kind::Int),
            Field("WHOLE", Kind::Int),
            Field("PAIR", Kind::Int),
            Field("POCKET_UNITS", Kind::Int),
            Method("of", of),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        let mut prop: Value;
        if u.truth(u.get(description, "fills_whole_pocket")?) {
            return Ok(Number(f64::from(u.int(u.get(this, "WHOLE")?))));
        }
        {
            let iteration_values = u.get(description, "item_properties")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                if (u.equals(u.get(prop, "prop_id")?, u.get(this, "POCKET_UNITS")?))
                    && (u.equals(
                        Number(f64::from(u.int(u.get(prop, "prop_value")?))),
                        Number(2.0),
                    ))
                {
                    return Ok(Number(f64::from(u.int(u.get(this, "PAIR")?))));
                }
            }
        }
        Ok(Number(f64::from(u.int(u.get(this, "HALF")?))))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HALF", Number(1.0))?;
        u.set(this, "WHOLE", Number(2.0))?;
        u.set(this, "PAIR", Number(3.0))?;
        u.set(this, "POCKET_UNITS", Number(166.0))?;
        Ok(Undefined)
    }
}

pub mod reroll_choice {
    use super::*;
    pub const REROLL_CHOICE: Panel = Panel {
        name: "survarium.constants.RerollChoice",
        base: "Object",
        interfaces: &[],
        shared: &[Field("KEEP_OLD", Kind::Uint)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KEEP_OLD", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod room_code {
    use super::*;
    pub const ROOM_CODE: Panel = Panel {
        name: "survarium.constants.RoomCode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PIN_NOT_4_DIGITS", Kind::Int),
            Field("NONE", Kind::Int),
            Field("UNKNOWN", Kind::Int),
            Field("WRONG_PIN", Kind::Int),
            Field("FULL", Kind::Int),
            Field("IN_MATCH", Kind::Int),
            Field("TOO_MANY", Kind::Int),
            Field("OUTDATED", Kind::Int),
            Field("BAD", Kind::Int),
            Field("MAINTENANCE", Kind::Int),
            Field("KICKED", Kind::Int),
            Field("CLAN_TEAM", Kind::Int),
            Field("GEAR_TOO_HIGH", Kind::Int),
            Field("KIT_UNFIT", Kind::Int),
            Field("PRESET_REFUSED", Kind::Int),
            Field("KIT_CANT_PLAY", Kind::Int),
            Field("PUBLIC_CREATE", Kind::Int),
            Field("SQUAD_LEADER", Kind::Int),
            Field("BOTS_AT_LIMIT", Kind::Int),
            Field("BOTS_NOT_READY", Kind::Int),
            Field("BOTS_PAUSE", Kind::Int),
            Field("NOT_MADE", Kind::Int),
            Field("TOO_FEW", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PIN_NOT_4_DIGITS", Number(-1.0))?;
        u.set(this, "UNKNOWN", Number(2.0))?;
        u.set(this, "WRONG_PIN", Number(3.0))?;
        u.set(this, "FULL", Number(4.0))?;
        u.set(this, "IN_MATCH", Number(5.0))?;
        u.set(this, "TOO_MANY", Number(6.0))?;
        u.set(this, "OUTDATED", Number(7.0))?;
        u.set(this, "BAD", Number(8.0))?;
        u.set(this, "MAINTENANCE", Number(9.0))?;
        u.set(this, "KICKED", Number(10.0))?;
        u.set(this, "CLAN_TEAM", Number(11.0))?;
        u.set(this, "GEAR_TOO_HIGH", Number(12.0))?;
        u.set(this, "KIT_UNFIT", Number(13.0))?;
        u.set(this, "PRESET_REFUSED", Number(14.0))?;
        u.set(this, "KIT_CANT_PLAY", Number(15.0))?;
        u.set(this, "PUBLIC_CREATE", Number(16.0))?;
        u.set(this, "SQUAD_LEADER", Number(17.0))?;
        u.set(this, "BOTS_AT_LIMIT", Number(18.0))?;
        u.set(this, "BOTS_NOT_READY", Number(19.0))?;
        u.set(this, "BOTS_PAUSE", Number(20.0))?;
        u.set(this, "NOT_MADE", Number(21.0))?;
        u.set(this, "TOO_FEW", Number(22.0))?;
        Ok(Undefined)
    }
}

pub mod room_fit {
    use super::*;
    pub const ROOM_FIT: Panel = Panel {
        name: "survarium.constants.RoomFit",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("YES", Kind::Int),
            Field("KIT", Kind::Int),
            Field("GEAR", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KIT", Number(1.0))?;
        u.set(this, "GEAR", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod room_kind {
    use super::*;
    pub const ROOM_KIND: Panel = Panel {
        name: "survarium.constants.RoomKind",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("OPEN", Kind::Int),
            Field("PIN", Kind::Int),
            Field("BOTS", Kind::Int),
            Method("hasPin", has_pin),
            Method("hasBots", has_bots),
            Method("isPrivate", is_private),
            Method("takesDropCard", takes_drop_card),
            Method("marks", marks),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn has_pin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(!u.equals(
            Number(f64::from(u.int(kind) & u.int(u.get(this, "PIN")?))),
            Number(0.0),
        )))
    }

    fn has_bots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(!u.equals(
            Number(f64::from(u.int(kind) & u.int(u.get(this, "BOTS")?))),
            Number(0.0),
        )))
    }

    fn is_private(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = u.send(this, "hasPin", &[kind])?;
            if u.truth(test) {
                test
            } else {
                u.send(this, "hasBots", &[kind])?
            }
        })))
    }

    fn takes_drop_card(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = u.send(this, "hasBots", &[kind])?;
            if u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.send(this, "hasPin", &[kind])?)))
            }
        })))
    }

    fn marks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));

        let out = u.list(&[]);
        if u.truth(u.send(this, "hasBots", &[kind])?) {
            u.send(out, "push", &[u.text("BOT")])?;
        }
        if u.truth(u.send(this, "hasPin", &[kind])?) {
            u.send(out, "push", &[u.text("PIN")])?;
        }
        Ok(out)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PIN", Number(1.0))?;
        u.set(this, "BOTS", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod room_phase {
    use super::*;
    pub const ROOM_PHASE: Panel = Panel {
        name: "survarium.constants.RoomPhase",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("WAITING", Kind::Int),
            Field("COUNTDOWN", Kind::Int),
            Field("IN_MATCH", Kind::Int),
            Field("VOTE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COUNTDOWN", Number(1.0))?;
        u.set(this, "IN_MATCH", Number(2.0))?;
        u.set(this, "VOTE", Number(3.0))?;
        Ok(Undefined)
    }
}

pub mod shop_filter {
    use super::*;
    pub const SHOP_FILTER: Panel = Panel {
        name: "survarium.constants.ShopFilter",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SHOP_AND_INVENTORY", Kind::Int),
            Field("SHOP", Kind::Int),
            Field("INVENTORY", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SHOP", Number(1.0))?;
        u.set(this, "INVENTORY", Number(2.0))?;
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
            Field("ITEMS", Kind::Int),
            Field("UPGRADES", Kind::Int),
            Field("AMMO", Kind::Int),
            Field("NO_FOCUS", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "EQUIPMENT", Number(1.0))?;
        u.set(this, "WEAPONS", Number(2.0))?;
        u.set(this, "ITEMS", Number(3.0))?;
        u.set(this, "UPGRADES", Number(4.0))?;
        u.set(this, "AMMO", Number(5.0))?;
        u.set(this, "NO_FOCUS", Number(-1.0))?;
        Ok(Undefined)
    }
}

pub mod voucher_type {
    use super::*;
    pub const VOUCHER_TYPE: Panel = Panel {
        name: "survarium.constants.VoucherType",
        base: "Object",
        interfaces: &[],
        shared: &[Field("DROP_CARD", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DROP_CARD", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod weapon_hands {
    use super::*;
    pub const WEAPON_HANDS: Panel = Panel {
        name: "survarium.constants.WeaponHands",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ONE_HANDED", Kind::Int),
            Field("TWO_HANDED", Kind::Int),
            Field("ALL", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TWO_HANDED", Number(1.0))?;
        u.set(this, "ALL", Number(2.0))?;
        Ok(Undefined)
    }
}
