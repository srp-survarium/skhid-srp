use super::*;

pub mod char_code {
    use super::*;
    pub const CHAR_CODE: Panel = Panel {
        name: "survarium.constants.CharCode",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PERIOD", Kind::Int),
            Field("SLASH", Kind::Int),
            Field("ZERO", Kind::Int),
            Field("NINE", Kind::Int),
            Field("COLON", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PERIOD", Number(46.0))?;
        u.set(this, "SLASH", Number(47.0))?;
        u.set(this, "ZERO", Number(48.0))?;
        u.set(this, "NINE", Number(57.0))?;
        u.set(this, "COLON", Number(58.0))?;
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

pub mod cursor {
    use super::*;
    pub const CURSOR: Panel = Panel {
        name: "survarium.constants.Cursor",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ARROW", Kind::Int),
            Field("BUTTON", Kind::Int),
            Field("OPEN_HAND", Kind::Int),
            Field("GRAB", Kind::Int),
            Field("ROTATE_HAND", Kind::Int),
            Field("IBEAM", Kind::Int),
            Field("MOVE", Kind::Int),
            Field("RESIZE_NESW", Kind::Int),
            Field("RESIZE_NWSE", Kind::Int),
            Field("ADD", Kind::Int),
            Field("REMOVE", Kind::Int),
            Field("WAIT", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ARROW", Number(1.0))?;
        u.set(this, "BUTTON", Number(2.0))?;
        u.set(this, "OPEN_HAND", Number(3.0))?;
        u.set(this, "GRAB", Number(4.0))?;
        u.set(this, "ROTATE_HAND", Number(5.0))?;
        u.set(this, "IBEAM", Number(6.0))?;
        u.set(this, "MOVE", Number(7.0))?;
        u.set(this, "RESIZE_NESW", Number(8.0))?;
        u.set(this, "RESIZE_NWSE", Number(9.0))?;
        u.set(this, "ADD", Number(10.0))?;
        u.set(this, "REMOVE", Number(11.0))?;
        u.set(this, "WAIT", Number(12.0))?;
        Ok(Undefined)
    }
}

pub mod item_defaults {
    use super::*;
    pub const ITEM_DEFAULTS: Panel = Panel {
        name: "survarium.constants.ItemDefaults",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("CAMO_AVAILABLE", Kind::Int),
            Field("DECAL_AVAILABLE", Kind::Int),
            Field("UPGRADES_AVAILABLE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CAMO_AVAILABLE", Number(1.0))?;
        u.set(this, "UPGRADES_AVAILABLE", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod item_dict_id {
    use super::*;
    pub const ITEM_DICT_ID: Panel = Panel {
        name: "survarium.constants.ItemDictId",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("AMMO_9X18_MAKAROV", Kind::Int),
            Field("GENERIC_MONEY", Kind::Int),
            Field("SCOPE_LEUPOLD", Kind::Int),
            Field("SCOPE_PSO_1", Kind::Int),
            Field("SCOPE_GIPERON", Kind::Int),
            Field("SCOPE_EOTECH_552", Kind::Int),
            Field("SCOPE_WALTHER_COMP2", Kind::Int),
            Field("SHOP_SCOPE_FIRST", Kind::Int),
            Field("SHOP_SCOPE_LAST", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "AMMO_9X18_MAKAROV", Number(70.0))?;
        u.set(this, "GENERIC_MONEY", Number(214.0))?;
        u.set(this, "SCOPE_LEUPOLD", Number(69.0))?;
        u.set(this, "SCOPE_PSO_1", Number(304.0))?;
        u.set(this, "SCOPE_GIPERON", Number(362.0))?;
        u.set(this, "SCOPE_EOTECH_552", Number(2206.0))?;
        u.set(this, "SCOPE_WALTHER_COMP2", Number(2207.0))?;
        u.set(this, "SHOP_SCOPE_FIRST", Number(2101.0))?;
        u.set(this, "SHOP_SCOPE_LAST", Number(2199.0))?;
        Ok(Undefined)
    }
}

pub mod item_place {
    use super::*;
    pub const ITEM_PLACE: Panel = Panel {
        name: "survarium.constants.ItemPlace",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("INVENTORY", Kind::Int),
            Field("SHOP", Kind::Int),
            Field("BUNDLE", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INVENTORY", Number(100.0))?;
        u.set(this, "SHOP", Number(200.0))?;
        u.set(this, "BUNDLE", Number(300.0))?;
        Ok(Undefined)
    }
}

pub const MESSAGE_ID: Panel = Panel {
    name: "survarium.constants.MessageId",
    base: "Object",
    interfaces: &[],
    shared: &[Field("AUTO", Kind::Int)],
    instance: &[],
    start: None,
    create: None,
};

pub mod modifier_type {
    use super::*;
    pub const MODIFIER_TYPE: Panel = Panel {
        name: "survarium.constants.ModifierType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ADD", Kind::Int),
            Field("MULTIPLY", Kind::Int),
            Field("INVALID", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MULTIPLY", Number(1.0))?;
        u.set(this, "INVALID", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod property_direction {
    use super::*;
    pub const PROPERTY_DIRECTION: Panel = Panel {
        name: "survarium.constants.PropertyDirection",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("LOWER_IS_BETTER", Kind::Int),
            Field("HIGHER_IS_BETTER", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HIGHER_IS_BETTER", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod renderer_state {
    use super::*;
    pub const RENDERER_STATE: Panel = Panel {
        name: "survarium.constants.RendererState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ACTIVE", Kind::Int),
            Field("NORMAL", Kind::Int),
            Field("LOCKED", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NORMAL", Number(1.0))?;
        u.set(this, "LOCKED", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod reward {
    use super::*;
    pub const REWARD: Panel = Panel {
        name: "survarium.constants.Reward",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("EXPERIENCE", Kind::Int),
            Field("REPUTATION", Kind::Int),
            Field("MONEY", Kind::Int),
            Field("ITEM", Kind::Int),
            Field("RATING", Kind::Int),
            Field("POINT", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "REPUTATION", Number(1.0))?;
        u.set(this, "MONEY", Number(2.0))?;
        u.set(this, "ITEM", Number(3.0))?;
        u.set(this, "RATING", Number(4.0))?;
        u.set(this, "POINT", Number(5.0))?;
        Ok(Undefined)
    }
}

pub mod squad_state {
    use super::*;
    pub const SQUAD_STATE: Panel = Panel {
        name: "survarium.constants.SquadState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("IN_SQUAD", Kind::Int),
            Field("STATE_2", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "IN_SQUAD", Number(1.0))?;
        u.set(this, "STATE_2", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod team_side {
    use super::*;
    pub const TEAM_SIDE: Panel = Panel {
        name: "survarium.constants.TeamSide",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Int),
            Field("ALLY", Kind::Int),
            Field("ENEMY", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ALLY", Number(1.0))?;
        u.set(this, "ENEMY", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod ui_sound {
    use super::*;
    pub const UI_SOUND: Panel = Panel {
        name: "survarium.constants.UiSound",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("CLICK", Kind::Int),
            Field("HOVER", Kind::Int),
            Field("PLAY_CLICK_IN", Kind::Int),
            Field("PLAY_CLICK_OUT", Kind::Int),
            Field("TYPE", Kind::Int),
            Field("MESSAGE", Kind::Int),
            Field("INVITE", Kind::Int),
            Field("BACKSPACE", Kind::Int),
            Field("MENU_SLIDE_IN", Kind::Int),
            Field("MENU_SLIDE_OUT", Kind::Int),
            Field("DAMAGE_PIERCED", Kind::Int),
            Field("DAMAGE_NOT_PIERCED", Kind::Int),
            Field("MENU_MESSAGE", Kind::Int),
            Field("AMMO_PICK_UP", Kind::Int),
            Field("MATCH_FOUND", Kind::Int),
            Field("SQUAD_PANEL_SLIDE", Kind::Int),
            Field("TASK_PANEL_SLIDE", Kind::Int),
            Field("TUTORIAL_SUCCESS", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "HOVER", Number(1.0))?;
        u.set(this, "PLAY_CLICK_IN", Number(2.0))?;
        u.set(this, "PLAY_CLICK_OUT", Number(3.0))?;
        u.set(this, "TYPE", Number(4.0))?;
        u.set(this, "MESSAGE", Number(5.0))?;
        u.set(this, "INVITE", Number(6.0))?;
        u.set(this, "BACKSPACE", Number(8.0))?;
        u.set(this, "MENU_SLIDE_IN", Number(9.0))?;
        u.set(this, "MENU_SLIDE_OUT", Number(10.0))?;
        u.set(this, "DAMAGE_PIERCED", Number(11.0))?;
        u.set(this, "DAMAGE_NOT_PIERCED", Number(12.0))?;
        u.set(this, "MENU_MESSAGE", Number(13.0))?;
        u.set(this, "AMMO_PICK_UP", Number(14.0))?;
        u.set(this, "MATCH_FOUND", Number(15.0))?;
        u.set(this, "SQUAD_PANEL_SLIDE", Number(16.0))?;
        u.set(this, "TASK_PANEL_SLIDE", Number(17.0))?;
        u.set(this, "TUTORIAL_SUCCESS", Number(18.0))?;
        Ok(Undefined)
    }
}
