use super::*;

pub const _MAP_BACK: Panel = Panel {
    name: "_mapBack",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod ammo_type {
    use super::*;
    pub const AMMO_TYPE: Panel = Panel {
        name: "ammoType",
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

pub const ARTIFACT: Panel = Panel {
    name: "Artifact",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const ARTIFACT_ARROW: Panel = Panel {
    name: "ArtifactArrow",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const ARTIFACT_MC: Panel = Panel {
    name: "ArtifactMC",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod artifact_status_indicator {
    use super::*;
    pub const ARTIFACT_STATUS_INDICATOR: Panel = Panel {
        name: "ArtifactStatusIndicator",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mask_", Kind::Reference),
            Method("set_progress", set_progress),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            u.get(this, "mask_")?,
            "gotoAndStop",
            &[Number((239.0) - (((u.number(value)) * (239.0)) / (100.0)))],
        )?;
        Ok(Undefined)
    }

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

pub mod artifact_status_indicator_line {
    use super::*;
    pub const ARTIFACT_STATUS_INDICATOR_LINE: Panel = Panel {
        name: "ArtifactStatusIndicatorLine",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mask_", Kind::Reference),
            Method("set_progress", set_progress),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(
            u.get(this, "mask_")?,
            "width",
            Number((111.0) * ((u.number(value)) / (100.0))),
        )?;
        Ok(Undefined)
    }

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

pub const BASE: Panel = Panel {
    name: "Base",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BASE_ENEMY: Panel = Panel {
    name: "BaseEnemy",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BASE_HIGHLIGHTED: Panel = Panel {
    name: "BaseHighlighted",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BLOOD_DRIP1: Panel = Panel {
    name: "Blood_drip1",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BLOOD_DRIP2: Panel = Panel {
    name: "Blood_drip2",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BLOOD_DRIP3: Panel = Panel {
    name: "Blood_drip3",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod blood_effect {
    use super::*;
    pub const BLOOD_EFFECT: Panel = Panel {
        name: "BloodEffect",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("layer_1", Kind::Reference),
            Field("layer_2", Kind::Reference),
            Field("layer_3", Kind::Reference),
            Field("layer_4", Kind::Reference),
            Method("update", update),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "layer_1")?,
            "alpha",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(0.25),
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[Number((u.number(value)) - (0.75)), Number(0.0)],
                        )?,
                    ],
                )?)) / (0.25),
            ),
        )?;
        u.set(
            u.get(this, "layer_2")?,
            "alpha",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(0.3),
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[Number((u.number(value)) - (0.5)), Number(0.0)],
                        )?,
                    ],
                )?)) / (0.3),
            ),
        )?;
        u.set(
            u.get(this, "layer_3")?,
            "alpha",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(0.3),
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[Number((u.number(value)) - (0.25)), Number(0.0)],
                        )?,
                    ],
                )?)) / (0.3),
            ),
        )?;
        u.set(
            u.get(this, "layer_4")?,
            "alpha",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(0.3),
                        u.send(u.class("Math")?, "max", &[value, Number(0.0)])?,
                    ],
                )?)) / (0.3),
            ),
        )?;
        Ok(Undefined)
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

pub mod blood_mark {
    use super::*;
    pub const BLOOD_MARK: Panel = Panel {
        name: "bloodMark",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame2", frame2),
            Method("frame3", frame3),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(1.0),
                u.get(this, "frame2")?,
                Number(2.0),
                u.get(this, "frame3")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const CALIBRI_BOLD_R: Panel = Panel {
    name: "CalibriBoldR",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod combat_log_battery_icon {
    use super::*;
    pub const COMBAT_LOG_BATTERY_ICON: Panel = Panel {
        name: "CombatLogBatteryIcon",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(47.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(24.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub const COMBAT_LOG_ITEM: Panel = Panel {
    name: "CombatLogItem",
    base: "survarium.controls.CombatLogItem",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod combat_log_pain_icon {
    use super::*;
    pub const COMBAT_LOG_PAIN_ICON: Panel = Panel {
        name: "CombatLogPainIcon",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(12.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(24.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_ricochet_icon {
    use super::*;
    pub const COMBAT_LOG_RICOCHET_ICON: Panel = Panel {
        name: "CombatLogRicochetIcon",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(40.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(32.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_wall_icon {
    use super::*;
    pub const COMBAT_LOG_WALL_ICON: Panel = Panel {
        name: "CombatLogWallIcon",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(40.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(30.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon100 {
    use super::*;
    pub const COMBAT_LOG_WEAPON100: Panel = Panel {
        name: "CombatLogWeapon100",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon101 {
    use super::*;
    pub const COMBAT_LOG_WEAPON101: Panel = Panel {
        name: "CombatLogWeapon101",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon102 {
    use super::*;
    pub const COMBAT_LOG_WEAPON102: Panel = Panel {
        name: "CombatLogWeapon102",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon103 {
    use super::*;
    pub const COMBAT_LOG_WEAPON103: Panel = Panel {
        name: "CombatLogWeapon103",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(38.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(17.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon104 {
    use super::*;
    pub const COMBAT_LOG_WEAPON104: Panel = Panel {
        name: "CombatLogWeapon104",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(60.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon105 {
    use super::*;
    pub const COMBAT_LOG_WEAPON105: Panel = Panel {
        name: "CombatLogWeapon105",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon106 {
    use super::*;
    pub const COMBAT_LOG_WEAPON106: Panel = Panel {
        name: "CombatLogWeapon106",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon107 {
    use super::*;
    pub const COMBAT_LOG_WEAPON107: Panel = Panel {
        name: "CombatLogWeapon107",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon108 {
    use super::*;
    pub const COMBAT_LOG_WEAPON108: Panel = Panel {
        name: "CombatLogWeapon108",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon109 {
    use super::*;
    pub const COMBAT_LOG_WEAPON109: Panel = Panel {
        name: "CombatLogWeapon109",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(27.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon110 {
    use super::*;
    pub const COMBAT_LOG_WEAPON110: Panel = Panel {
        name: "CombatLogWeapon110",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon111 {
    use super::*;
    pub const COMBAT_LOG_WEAPON111: Panel = Panel {
        name: "CombatLogWeapon111",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon112 {
    use super::*;
    pub const COMBAT_LOG_WEAPON112: Panel = Panel {
        name: "CombatLogWeapon112",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(56.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon113 {
    use super::*;
    pub const COMBAT_LOG_WEAPON113: Panel = Panel {
        name: "CombatLogWeapon113",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon114 {
    use super::*;
    pub const COMBAT_LOG_WEAPON114: Panel = Panel {
        name: "CombatLogWeapon114",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(56.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon115 {
    use super::*;
    pub const COMBAT_LOG_WEAPON115: Panel = Panel {
        name: "CombatLogWeapon115",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(56.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon53 {
    use super::*;
    pub const COMBAT_LOG_WEAPON53: Panel = Panel {
        name: "CombatLogWeapon53",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(72.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon54 {
    use super::*;
    pub const COMBAT_LOG_WEAPON54: Panel = Panel {
        name: "CombatLogWeapon54",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(67.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(17.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon55 {
    use super::*;
    pub const COMBAT_LOG_WEAPON55: Panel = Panel {
        name: "CombatLogWeapon55",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(82.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon56 {
    use super::*;
    pub const COMBAT_LOG_WEAPON56: Panel = Panel {
        name: "CombatLogWeapon56",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(61.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(22.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon57 {
    use super::*;
    pub const COMBAT_LOG_WEAPON57: Panel = Panel {
        name: "CombatLogWeapon57",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(44.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(19.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon58 {
    use super::*;
    pub const COMBAT_LOG_WEAPON58: Panel = Panel {
        name: "CombatLogWeapon58",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(28.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon59 {
    use super::*;
    pub const COMBAT_LOG_WEAPON59: Panel = Panel {
        name: "CombatLogWeapon59",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(67.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(26.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon60 {
    use super::*;
    pub const COMBAT_LOG_WEAPON60: Panel = Panel {
        name: "CombatLogWeapon60",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(62.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(16.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon61 {
    use super::*;
    pub const COMBAT_LOG_WEAPON61: Panel = Panel {
        name: "CombatLogWeapon61",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon62 {
    use super::*;
    pub const COMBAT_LOG_WEAPON62: Panel = Panel {
        name: "CombatLogWeapon62",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(82.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon63 {
    use super::*;
    pub const COMBAT_LOG_WEAPON63: Panel = Panel {
        name: "CombatLogWeapon63",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(20.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon64 {
    use super::*;
    pub const COMBAT_LOG_WEAPON64: Panel = Panel {
        name: "CombatLogWeapon64",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(24.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon65 {
    use super::*;
    pub const COMBAT_LOG_WEAPON65: Panel = Panel {
        name: "CombatLogWeapon65",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(71.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(24.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon66 {
    use super::*;
    pub const COMBAT_LOG_WEAPON66: Panel = Panel {
        name: "CombatLogWeapon66",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(65.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(17.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon67 {
    use super::*;
    pub const COMBAT_LOG_WEAPON67: Panel = Panel {
        name: "CombatLogWeapon67",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(66.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(20.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon68 {
    use super::*;
    pub const COMBAT_LOG_WEAPON68: Panel = Panel {
        name: "CombatLogWeapon68",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(66.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(23.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon70 {
    use super::*;
    pub const COMBAT_LOG_WEAPON70: Panel = Panel {
        name: "CombatLogWeapon70",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(61.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(26.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon71 {
    use super::*;
    pub const COMBAT_LOG_WEAPON71: Panel = Panel {
        name: "CombatLogWeapon71",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(59.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(18.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon72 {
    use super::*;
    pub const COMBAT_LOG_WEAPON72: Panel = Panel {
        name: "CombatLogWeapon72",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(59.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(28.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon74 {
    use super::*;
    pub const COMBAT_LOG_WEAPON74: Panel = Panel {
        name: "CombatLogWeapon74",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(87.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(28.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon75 {
    use super::*;
    pub const COMBAT_LOG_WEAPON75: Panel = Panel {
        name: "CombatLogWeapon75",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(87.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(26.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon77 {
    use super::*;
    pub const COMBAT_LOG_WEAPON77: Panel = Panel {
        name: "CombatLogWeapon77",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(49.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon78 {
    use super::*;
    pub const COMBAT_LOG_WEAPON78: Panel = Panel {
        name: "CombatLogWeapon78",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(24.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon79 {
    use super::*;
    pub const COMBAT_LOG_WEAPON79: Panel = Panel {
        name: "CombatLogWeapon79",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(87.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(28.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon80 {
    use super::*;
    pub const COMBAT_LOG_WEAPON80: Panel = Panel {
        name: "CombatLogWeapon80",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(70.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(28.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon82 {
    use super::*;
    pub const COMBAT_LOG_WEAPON82: Panel = Panel {
        name: "CombatLogWeapon82",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon83 {
    use super::*;
    pub const COMBAT_LOG_WEAPON83: Panel = Panel {
        name: "CombatLogWeapon83",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon84 {
    use super::*;
    pub const COMBAT_LOG_WEAPON84: Panel = Panel {
        name: "CombatLogWeapon84",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon85 {
    use super::*;
    pub const COMBAT_LOG_WEAPON85: Panel = Panel {
        name: "CombatLogWeapon85",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(55.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(11.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon86 {
    use super::*;
    pub const COMBAT_LOG_WEAPON86: Panel = Panel {
        name: "CombatLogWeapon86",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(28.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(16.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon95 {
    use super::*;
    pub const COMBAT_LOG_WEAPON95: Panel = Panel {
        name: "CombatLogWeapon95",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon96 {
    use super::*;
    pub const COMBAT_LOG_WEAPON96: Panel = Panel {
        name: "CombatLogWeapon96",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(49.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(17.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon97 {
    use super::*;
    pub const COMBAT_LOG_WEAPON97: Panel = Panel {
        name: "CombatLogWeapon97",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon98 {
    use super::*;
    pub const COMBAT_LOG_WEAPON98: Panel = Panel {
        name: "CombatLogWeapon98",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(50.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(21.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod combat_log_weapon99 {
    use super::*;
    pub const COMBAT_LOG_WEAPON99: Panel = Panel {
        name: "CombatLogWeapon99",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(21.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(15.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub const DEBUG_ANIMATION_ELEMENT: Panel = Panel {
    name: "debug_animation_element",
    base: "survarium.debug.DamageRender",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod default_label12 {
    use super::*;
    pub const DEFAULT_LABEL12: Panel = Panel {
        name: "DefaultLabel12",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10), Method("frame20", frame20)],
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label2 {
    use super::*;
    pub const DEFAULT_LABEL2: Panel = Panel {
        name: "DefaultLabel2",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label3 {
    use super::*;
    pub const DEFAULT_LABEL3: Panel = Panel {
        name: "DefaultLabel3",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label33 {
    use super::*;
    pub const DEFAULT_LABEL33: Panel = Panel {
        name: "DefaultLabel33",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10), Method("frame20", frame20)],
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label34 {
    use super::*;
    pub const DEFAULT_LABEL34: Panel = Panel {
        name: "DefaultLabel34",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10), Method("frame20", frame20)],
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label35 {
    use super::*;
    pub const DEFAULT_LABEL35: Panel = Panel {
        name: "DefaultLabel35",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10), Method("frame20", frame20)],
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_label4 {
    use super::*;
    pub const DEFAULT_LABEL4: Panel = Panel {
        name: "DefaultLabel4",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10), Method("frame20", frame20)],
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_scrolling_list {
    use super::*;
    pub const DEFAULT_SCROLLING_LIST: Panel = Panel {
        name: "DefaultScrollingList",
        base: "scaleform.clik.controls.ScrollingList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ScrollingList", &[])?;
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
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod default_status_indicator {
    use super::*;
    pub const DEFAULT_STATUS_INDICATOR: Panel = Panel {
        name: "DefaultStatusIndicator",
        base: "scaleform.clik.controls.StatusIndicator",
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
        u.base_init(this, "scaleform.clik.controls.StatusIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod default_status_indicator_red {
    use super::*;
    pub const DEFAULT_STATUS_INDICATOR_RED: Panel = Panel {
        name: "DefaultStatusIndicatorRed",
        base: "scaleform.clik.controls.StatusIndicator",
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
        u.base_init(this, "scaleform.clik.controls.StatusIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod direction_hit_mark {
    use super::*;
    pub const DIRECTION_HIT_MARK: Panel = Panel {
        name: "DirectionHitMark",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame49", frame49)],
        start: None,
        create: Some(build),
    };

    fn frame49(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(48.0), u.get(this, "frame49")?],
        )?;
        Ok(Undefined)
    }
}

pub const DROP_TEXT: Panel = Panel {
    name: "DropText",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod faction_emblem_black_market {
    use super::*;
    pub const FACTION_EMBLEM_BLACK_MARKET: Panel = Panel {
        name: "FactionEmblemBlackMarket",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(66.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(69.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod faction_emblem_border {
    use super::*;
    pub const FACTION_EMBLEM_BORDER: Panel = Panel {
        name: "FactionEmblemBorder",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(63.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(64.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod faction_emblem_renaissance {
    use super::*;
    pub const FACTION_EMBLEM_RENAISSANCE: Panel = Panel {
        name: "FactionEmblemRenaissance",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(59.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(63.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod faction_emblem_scavengers {
    use super::*;
    pub const FACTION_EMBLEM_SCAVENGERS: Panel = Panel {
        name: "FactionEmblemScavengers",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(42.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(69.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub const FIXED_TEXT_PLAYER_NAME: Panel = Panel {
    name: "FixedTextPlayerName",
    base: "survarium.controls.FixedTextDots",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod flag {
    use super::*;
    pub const FLAG: Panel = Panel {
        name: "Flag",
        base: "survarium.controls.MinimapObjectBasix",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame2", frame2),
            Method("frame3", frame3),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.MinimapObjectBasix", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(1.0),
                u.get(this, "frame2")?,
                Number(2.0),
                u.get(this, "frame3")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const FNY1: Panel = Panel {
    name: "Fny1",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FNY2: Panel = Panel {
    name: "Fny2",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_01: Panel = Panel {
    name: "Font_01",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_02: Panel = Panel {
    name: "Font_02",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_03: Panel = Panel {
    name: "Font_03",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_04: Panel = Panel {
    name: "Font_04",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_05: Panel = Panel {
    name: "Font_05",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_06: Panel = Panel {
    name: "Font_06",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_07: Panel = Panel {
    name: "Font_07",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_08: Panel = Panel {
    name: "Font_08",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_1: Panel = Panel {
    name: "Font_1",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod game_info {
    use super::*;
    pub const GAME_INFO: Panel = Panel {
        name: "GameInfo",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("syncIcon", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("container", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.send(u.get(this, "syncIcon")?, "gotoAndStop", &[Number(1.0)])?;
        u.send(
            u.path(this, &["syncIcon", "arrowsContainer"])?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(1.0)])?;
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

pub mod grenade_effect {
    use super::*;
    pub const GRENADE_EFFECT: Panel = Panel {
        name: "GrenadeEffect",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mud_layer", Kind::Reference),
            Field("flare_layer", Kind::Reference),
            Method("update", update),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(u.class("Math")?, "min", &[value, Number(1.0)])?));
        u.set(u.get(this, "flare_layer")?, "alpha", value)?;
        u.set(u.get(this, "mud_layer")?, "alpha", value)?;
        Ok(Undefined)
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

pub mod held_updates {
    use super::*;
    pub const HELD_UPDATES: Panel = Panel {
        name: "HeldUpdates",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("players", Kind::Reference),
            Field("local", Kind::Reference),
            Method("keepLocal", keep_local),
        ],
        start: None,
        create: None,
    };

    fn keep_local(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let rotation = Number(u.number(Value::arg(args, 2)));
        let team = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        if u.get(this, "local")?.missing() {
            u.set(this, "local", u.list(&[x, y, rotation, team]))?;
            return Ok(Undefined);
        }
        u.put(u.get(this, "local")?, Number(0.0), x)?;
        u.put(u.get(this, "local")?, Number(1.0), y)?;
        u.put(u.get(this, "local")?, Number(2.0), rotation)?;
        u.put(u.get(this, "local")?, Number(3.0), team)?;
        Ok(Undefined)
    }
}

pub mod hit_mark {
    use super::*;
    pub const HIT_MARK: Panel = Panel {
        name: "hitMark",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame10", frame10)],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(9.0), u.get(this, "frame10")?],
        )?;
        Ok(Undefined)
    }
}

pub mod hit_mark_container {
    use super::*;
    pub const HIT_MARK_CONTAINER: Panel = Panel {
        name: "hitMarkContainer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("smbBloodMark", Kind::Reference),
            Method("frame1", frame1),
            Method("frame120", frame120),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "smbBloodMark")?,
            "gotoAndStop",
            &[u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.send(u.class("Math")?, "random", &[])?)) * (3.0),
                )],
            )?],
        )?;
        Ok(Undefined)
    }

    fn frame120(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(119.0),
                u.get(this, "frame120")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod hit_text {
    use super::*;
    pub const HIT_TEXT: Panel = Panel {
        name: "HitText",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("container2", Kind::Reference),
            Field("friction", Kind::Number),
            Field("gravity", Kind::Number),
            Field("dist", Kind::Number),
            Field("to_rad", Kind::Number),
            Field("speedX", Kind::Number),
            Field("speedY", Kind::Number),
            Method("step", step),
            Method("startMove", start_move),
            Method("frame1", frame1),
            Method("frame22", frame22),
        ],
        start: None,
        create: Some(build),
    };

    fn step(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "speedX",
            Number((u.number(u.get(this, "speedX")?)) * (u.number(u.get(this, "friction")?))),
        )?;
        u.set(
            this,
            "speedY",
            Number((u.number(u.get(this, "speedY")?)) * (u.number(u.get(this, "friction")?))),
        )?;
        u.set(
            this,
            "speedY",
            u.plus(u.get(this, "speedY")?, u.get(this, "gravity")?),
        )?;
        u.set(this, "x", u.plus(u.get(this, "x")?, u.get(this, "speedX")?))?;
        u.set(this, "y", u.plus(u.get(this, "y")?, u.get(this, "speedY")?))?;
        if u.compare(u.get(this, "speedY")?, Number(0.0), Comparison::Greater) {
            {
                let target_obj = u.get(this, "container2")?;
                u.set(
                    target_obj,
                    "alpha",
                    Number((u.number(u.get(target_obj, "alpha")?)) - (0.075)),
                )?
            };
            if u.compare(
                u.path(this, &["container2", "alpha"])?,
                Number(0.0),
                Comparison::LessEqual,
            ) {
                u.send(
                    this,
                    "removeEventListener",
                    &[
                        u.get(u.class("Event")?, "ENTER_FRAME")?,
                        u.get(this, "step")?,
                    ],
                )?;
                u.send(u.get(this, "parent")?, "removeChild", &[this])?;
            }
        }
        Ok(Undefined)
    }

    fn start_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dir = Number(f64::from(u.int(Value::arg(args, 0))));
        let value = Number(u.number(Value::arg(args, 1)));
        let killed = Flag(u.truth(Value::arg(args, 2)));
        u.set(
            this,
            "speedX",
            Number(
                (-(u.number(u.get(this, "dist")?)))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "cos",
                        &[Number((u.number(dir)) * (u.number(u.get(this, "to_rad")?)))],
                    )?)),
            ),
        )?;
        u.set(
            this,
            "speedY",
            Number(
                (-(u.number(u.get(this, "dist")?)))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "sin",
                        &[Number((u.number(dir)) * (u.number(u.get(this, "to_rad")?)))],
                    )?)),
            ),
        )?;
        u.set(
            u.path(this, &["container2", "textField"])?,
            "text",
            u.plus(u.send(value, "toFixed", &[Number(1.0)])?, u.text("%")),
        )?;
        if u.truth(killed) {
            u.set(
                u.path(this, &["container2", "textField"])?,
                "textColor",
                Number(16724787.0),
            )?;
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "step")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame22(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.set(this, "visible", Flag(false))?;
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "friction", Number(0.98))?;
        u.set(this, "gravity", Number(0.8))?;
        u.set(this, "dist", Number(13.0))?;
        u.set(this, "to_rad", Number(0.017453292519943295))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(21.0),
                u.get(this, "frame22")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod hud {
    use super::*;
    pub const HUD: Panel = Panel {
        name: "HUD",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("FREEZE_BAR_WIDTH", Kind::Number),
            Method("freezeClock", freeze_clock),
            Field("REVEALED_ON_MINIMAP", Kind::Boolean),
            Field("REVEAL_POPUP_MS", Kind::Uint),
            Field("NOTICE_SIZE", Kind::Uint),
            Field("NOTICE_SHIFT", Kind::Uint),
            Field("NOTICE_GAP", Kind::Number),
        ],
        instance: &[
            Field("chat", Kind::Reference),
            Field("minimap", Kind::Reference),
            Field("crosshair", Kind::Reference),
            Field("ammoInd", Kind::Reference),
            Field("hud_overlay", Kind::Reference),
            Field("damageDebug", Kind::Reference),
            Field("quick_slots", Kind::Reference),
            Field("combatLog", Kind::Reference),
            Field("damageInd", Kind::Reference),
            Field("oxygen_count", Kind::Reference),
            Field("warning_indicator", Kind::Reference),
            Field("connectionInfo", Kind::Reference),
            Field("container_icon", Kind::Reference),
            Field("progress_indicator", Kind::Reference),
            Field("pregameInfo", Kind::Reference),
            Field("questList", Kind::Reference),
            Field("questTaskList", Kind::Reference),
            Field("contextInfo3", Kind::Reference),
            Field("contextInfo2", Kind::Reference),
            Field("contextInfo", Kind::Reference),
            Field("player_list", Kind::Reference),
            Field("_rowMenu", Kind::Reference),
            Field("critInd", Kind::Reference),
            Field("playerInfo", Kind::Reference),
            Field("gameInfo", Kind::Reference),
            Field("layout", Kind::Reference),
            Field("_kitPanel", Kind::Reference),
            Field("_profilePanel", Kind::Reference),
            Field("_chatTyping", Kind::Boolean),
            Field("_artefactOfferKey", Kind::String),
            Field("_artefactOfferValue", Kind::String),
            Field("_nativeContext", Kind::Reference),
            Method("show_artefact_offer", show_artefact_offer),
            Method("refresh_context", refresh_context),
            Field("_itemFactory", Kind::Reference),
            Field("itemDescriptor", Kind::Reference),
            Field("hitmarkContainer", Kind::Reference),
            Field("effects", Kind::Reference),
            Field("effectsDepth", Kind::Reference),
            Field("effectsDict", Kind::Reference),
            Field("effectContainer", Kind::Reference),
            Field("deathEyes", Kind::Reference),
            Field("roundFade", Kind::Reference),
            Field("BLOOD_EFFECT", Kind::Uint),
            Field("BLOOD_DRIP1", Kind::Uint),
            Field("BLOOD_DRIP2", Kind::Uint),
            Field("BLOOD_DRIP3", Kind::Uint),
            Field("GRENADE_EFFECT", Kind::Uint),
            Field("ammo_size_last", Kind::Int),
            Field("tempo", Kind::Number),
            Field("_timeout", Kind::Int),
            Field("_lastMessage", Kind::String),
            Field("_context_distance", Kind::Number),
            Field("_last_rotation", Kind::Number),
            Field("_reflow", Kind::Boolean),
            Field("_artifacts", Kind::Uint),
            Field("_warningTimeout", Kind::Uint),
            Field("_contextTimeout", Kind::Uint),
            Field("_contextTimeout2", Kind::Uint),
            Field("_gameType", Kind::Uint),
            Field("textIndex", Kind::Int),
            Field("_fps", Kind::Uint),
            Field("_latency", Kind::Uint),
            Field("_lowFps", Kind::Boolean),
            Field("_lowLatency", Kind::Boolean),
            Field("indexOfLevel", Kind::Uint),
            Field("tabMinimap", Kind::Reference),
            Field("_pointsTimer", Kind::Reference),
            Field("GAME_MODE_TEAMDEATHMATCH", Kind::Uint),
            Field("GAME_MODE_RESEARCH", Kind::Uint),
            Field("GAME_MODE_FREE_FOR_ALL", Kind::Uint),
            Field("_ffaProgress", Kind::Reference),
            Field("GAME_MODE_CATCH_BATTERY", Kind::Uint),
            Field("catchRow", Kind::Reference),
            Field("_catch", Kind::Reference),
            Field("GAME_MODE_ARMS_RACE", Kind::Uint),
            Field("GAME_MODE_ARTEFACT_HUNT", Kind::Uint),
            Field("huntRow", Kind::Reference),
            Field("_hunt", Kind::Reference),
            Field("researchUnits", Kind::Reference),
            Field("_researchCountdowns", Kind::Reference),
            Field("voiceSpeakers", Kind::Reference),
            Field("_researchX", Kind::Number),
            Field("_researchY", Kind::Number),
            Field("grid_sprite", Kind::Reference),
            Field("_superHeight", Kind::Uint),
            Field("_superWidth", Kind::Uint),
            Field("scaleFactor", Kind::Number),
            Method("onAddedToStage", on_added_to_stage),
            Method("start", start),
            Method("show_tutorial_slide", show_tutorial_slide),
            Method("create_bitmap_data", create_bitmap_data),
            Method("onInitRender", on_init_render),
            Method("init", init),
            Method("onProfileChanged", on_profile_changed),
            Method("select_player_profile", select_player_profile),
            Method("select_kit_key", select_kit_key),
            Field("_stageLayer", Kind::Reference),
            Field("_interfaceHidden", Kind::Boolean),
            Method("hide_interface", hide_interface),
            Method("setInterfaceHidden", set_interface_hidden),
            Method("interface_hidden", interface_hidden),
            Field("_keptLayer", Kind::Reference),
            Field("_forcedView", Kind::Reference),
            Field("_warTeams", Kind::Reference),
            Field("_allyHeader", Kind::Reference),
            Field("_enemyHeader", Kind::Reference),
            Field("_slotCharge", Kind::Reference),
            Field("_aimCharge", Kind::Reference),
            Field("_modeNotice", Kind::Reference),
            Field("_message", Kind::Reference),
            Field("_messageShift", Kind::Uint),
            Field("_messagesFloor", Kind::Number),
            Field("_revealNotice", Kind::Reference),
            Field("_freezeNotice", Kind::Reference),
            Field("_freezeResult", Kind::String),
            Field("_freezeContext", Kind::Reference),
            Field("_freezeWasFrozen", Kind::Boolean),
            Field("_frozen", Kind::Reference),
            Field("_revealed", Kind::Reference),
            Field("_pregameText", Kind::String),
            Field("_roomHistory", Kind::Reference),
            Method("showRoomLine", show_room_line),
            Method("onRoomHistoryFrame", on_room_history_frame),
            Method("followRoomHistory", follow_room_history),
            Method("onIntroductionFrame", on_introduction_frame),
            Method("underTimer", under_timer),
            Method("followModeNotice", follow_mode_notice),
            Method("mode_notice", mode_notice),
            Method("force_interface_hidden", force_interface_hidden),
            Method("srp_faction_wars_teams", srp_faction_wars_teams),
            Method("showTeamFactions", show_team_factions),
            Method("interface_forced", interface_forced),
            Method("keptWhenForced", kept_when_forced),
            Method("keptOnTab", kept_on_tab),
            Method("keptWhileTyping", kept_while_typing),
            Method("holdChatHistory", hold_chat_history),
            Method("keepLaidOut", keep_laid_out),
            Method("addChild", add_child),
            Method("addChildAt", add_child_at),
            Method("setChildIndex", set_child_index),
            Method("keepStageLayerOnTop", keep_stage_layer_on_top),
            Method("placeEffects", place_effects),
            Method("setup_player_profiles", setup_player_profiles),
            Method("srp_kit_preview", srp_kit_preview),
            Method("toggleMinimap", toggle_minimap),
            Method("set_localization_data", set_localization_data),
            Method("show_profiles_selector", show_profiles_selector),
            Method("set_game_stats", set_game_stats),
            Method("set_fps_stats", set_fps_stats),
            Method("set_latency_stats", set_latency_stats),
            Method("updateStatsWarning", update_stats_warning),
            Method("set_quests_alpha", set_quests_alpha),
            Field("_minimapPosition", Kind::Int),
            Method("set_minimap_position", set_minimap_position),
            Method("placeMinimap", place_minimap),
            Method("onMinimapLoaded", on_minimap_loaded),
            Method("set_quests_progress", set_quests_progress),
            Method("show_quests_progress", show_quests_progress),
            Method("setlayout", setlayout),
            Method(
                "update_current_player_weapon_stats",
                update_current_player_weapon_stats,
            ),
            Method("add_effect", add_effect),
            Method("update_effect", update_effect),
            Method("remove_effect", remove_effect),
            Method("show_players_list_button", show_players_list_button),
            Method("set_online_player", set_online_player),
            Method("focus_chat", focus_chat),
            Method("set_friends_list", set_friends_list),
            Method("active_tab_id", active_tab_id),
            Method("show_chat", show_chat),
            Method("set_mode", set_mode),
            Method("finish_typing_message", finish_typing_message),
            Method("focus_tab", focus_tab),
            Method("add_chat_message", add_chat_message),
            Method("next_tab", next_tab),
            Method("previous_tab", previous_tab),
            Method("clear_channel", clear_channel),
            Method("set_local_player", set_local_player),
            Method("add_tab", add_tab),
            Method("remove_tab", remove_tab),
            Method("set_channels", set_channels),
            Method("start_message", start_message),
            Method("actualInput", actual_input),
            Method("tab_channel", tab_channel),
            Method("add_blood_drip", add_blood_drip),
            Method("srp_hold_charge", srp_hold_charge),
            Method("set_quick_slot_activity", set_quick_slot_activity),
            Method("fill_slot", fill_slot),
            Method("onRender", on_render),
            Method("fill_slots", fill_slots),
            Method("set_player_hp", set_player_hp),
            Method("damage_fill_names", damage_fill_names),
            Method("part_hp", part_hp),
            Method("crit_part", crit_part),
            Method("set_radiation", set_radiation),
            Method("show_stamina", show_stamina),
            Method("set_stamina", set_stamina),
            Method("set_toxic", set_toxic),
            Method("set_bleeding", set_bleeding),
            Method("hit_player", hit_player),
            Method("show_radiation_indicator", show_radiation_indicator),
            Method("play_radiation_hit", play_radiation_hit),
            Method("set_radiation_progress", set_radiation_progress),
            Method("add_log_message", add_log_message),
            Method("set_crosshair_size", set_crosshair_size),
            Method("set_crosshair_damage", set_crosshair_damage),
            Method("crosshair_enemy_hit", crosshair_enemy_hit),
            Method("srp_hud_options", srp_hud_options),
            Field("_perfReadout", Kind::Reference),
            Method("srp_perf_readout", srp_perf_readout),
            Field("_scoresHidden", Kind::Boolean),
            Method("showScores", show_scores),
            Method("show_oxygen", show_oxygen),
            Method("set_oxygen", set_oxygen),
            Method("set_teams_names", set_teams_names),
            Method("list_set_players", list_set_players),
            Method("show_map_names", show_map_names),
            Field("_mapNamesAlt", Kind::Boolean),
            Field("_mapNamesAlways", Kind::Boolean),
            Field("_minimapNames", Kind::Boolean),
            Method("showMapNames", show_map_names_2),
            Method("list_update_player", list_update_player),
            Method("show_player_list", show_player_list),
            Method("srp_player_menu", srp_player_menu),
            Method("srp_friend_request", srp_friend_request),
            Method("srp_chat_mute", srp_chat_mute),
            Method("show_debug_damage", show_debug_damage),
            Method("show_premium_players", show_premium_players),
            Method("show_pregame", show_pregame),
            Method("set_pregame", set_pregame),
            Method("show_game_info", show_game_info),
            Method("show_crosshair", show_crosshair),
            Method("show_ammo", show_ammo),
            Method("show_slots", show_slots),
            Method("set_weapon_fire_queue_size", set_weapon_fire_queue_size),
            Method("set_weapon_ammo_size", set_weapon_ammo_size),
            Method("set_weapon_ammo_type", set_weapon_ammo_type),
            Method("set_ammo", set_ammo),
            Method("set_body_part_hp", set_body_part_hp),
            Method("crit_player_body_part", crit_player_body_part),
            Method("set_body_part_state", set_body_part_state),
            Method("heal_player_body_part", heal_player_body_part),
            Method("reset_damage_indicator", reset_damage_indicator),
            Method("reset", reset),
            Method("srp_voice_talking", srp_voice_talking),
            Method("srp_voice_menu", srp_voice_menu),
            Method("srp_voice_mute", srp_voice_mute),
            Method("clear_minimap", clear_minimap),
            Method("set_minimap_props", set_minimap_props),
            Method("updateFullMinimapLayout", update_full_minimap_layout),
            Method("update_objects", update_objects),
            Method("update_players", update_players),
            Method("update_local_player", update_local_player),
            Method("set_rotable", set_rotable),
            Method("set_game_type", set_game_type),
            Method("freeze_tag_score", freeze_tag_score),
            Method("freeze_tag_update", freeze_tag_update),
            Method("showFreezeResult", show_freeze_result),
            Method("freeze_tag_rows", freeze_tag_rows),
            Method("showFrozen", show_frozen),
            Method("freeze_tag_revealed", freeze_tag_revealed),
            Method("freeze_tag_reveal", freeze_tag_reveal),
            Method("resetRevealNotice", reset_reveal_notice),
            Read("freezeNotice", get_freeze_notice),
            Method("showShortMessage", show_short_message),
            Method("placeShortMessages", place_short_messages),
            Method("modeNoticeFloor", mode_notice_floor),
            Method("followShortMessages", follow_short_messages),
            Method("showRevealed", show_revealed),
            Method("set_ffa_progress", set_ffa_progress),
            Method("set_match_time_progress", set_match_time_progress),
            Method("set_match_time", set_match_time),
            Method("matchTime", match_time),
            Method("show_context", show_context),
            Method("show_context_message", show_context_message),
            Method("set_parameterized_message", set_parameterized_message),
            Method("hideParameterized", hide_parameterized),
            Method("set_warning_message", set_warning_message),
            Method("hideWarning", hide_warning),
            Method("set_context_message", set_context_message),
            Method("hideContext", hide_context),
            Method("add_points", add_points),
            Method("removePoints", remove_points),
            Method("set_context", set_context),
            Method("hide_context", hide_context_2),
            Method("set_tickets_required", set_tickets_required),
            Method("set_artifacts_required", set_artifacts_required),
            Method("setTeams", set_teams),
            Method("set_last_players", set_last_players),
            Method("set_game_progress", set_game_progress),
            Method("research_update", research_update),
            Method("artefact_hunt_update", artefact_hunt_update),
            Method("catch_battery_update", catch_battery_update),
            Method("catch_battery_held", catch_battery_held),
            Method("arms_race_kills", arms_race_kills),
            Field("LADDER_KILLS", Kind::Int),
            Method("endArmsRace", end_arms_race),
            Method("drawCatchBattery", draw_catch_battery),
            Method("endCatchBattery", end_catch_battery),
            Method("drawArtefactHunt", draw_artefact_hunt),
            Method("endArtefactHunt", end_artefact_hunt),
            Method("drawHuntBars", draw_hunt_bars),
            Field("_huntBarsAt", Kind::Reference),
            Method("spreadHuntBars", spread_hunt_bars),
            Method("topRow", top_row),
            Method("followTopRow", follow_top_row),
            Method("placeTopRow", place_top_row),
            Method("followIndicator", follow_indicator),
            Method("onResearchFrame", on_research_frame),
            Method("placeResearchCountdowns", place_research_countdowns),
            Method("set_artifacts_progress", set_artifacts_progress),
            Method("set_dead_black", set_dead_black),
            Method("set_respawn_time", set_respawn_time),
            Method("set_capture_progress", set_capture_progress),
            Method("on_hit", on_hit),
            Method("on_hit_v", on_hit_v),
            Method("show_container_icon", show_container_icon),
            Method("hide_container_icon", hide_container_icon),
            Method("show_warning_indicator", show_warning_indicator),
            Method("set_crosshair_position", set_crosshair_position),
            Method("sortEffects", sort_effects),
            Method("create_grid", create_grid),
            Read("stageWidth", get_stage_width),
            Read("stageHeight", get_stage_height),
            Method("onResize", on_resize),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show_artefact_offer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        let value = u.coerce(args.get(1).copied().unwrap_or(u.text("")), Kind::String);
        u.set(
            this,
            "_artefactOfferKey",
            if key.missing() { u.text("") } else { key },
        )?;
        u.set(
            this,
            "_artefactOfferValue",
            if value.missing() { u.text("") } else { value },
        )?;
        u.send(this, "refresh_context", &[])?;
        Ok(Undefined)
    }

    fn refresh_context(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "contextInfo")?)) {
            return Ok(Undefined);
        }
        let freeze = Flag(u.truth({
            let test = Flag(u.equals(u.get(this, "_gameType")?, Number(12.0)));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.get(this, "_freezeContext")?.missing())
            }
        }));
        let context = if u.truth(freeze) {
            u.get(this, "_freezeContext")?
        } else {
            u.get(this, "_nativeContext")?
        };
        let offer = Flag(u.truth({
            let test = Flag(!(u.truth(freeze)));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.path(this, &["_artefactOfferKey", "length"])?, Number(0.0)))
            }
        }));
        u.set(
            u.get(this, "contextInfo")?,
            "visible",
            if u.truth(offer) {
                {
                    let test = Flag(!(u.truth(u.get(this, "_chatTyping")?)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(u.path(this, &["_profilePanel", "visible"])?)))
                    }
                }
            } else {
                if u.truth(freeze) {
                    Flag(!(u.truth(u.get(this, "_chatTyping")?)))
                } else {
                    u.get(context, "visible")?
                }
            },
        )?;
        if !(u.truth(u.path(this, &["contextInfo", "visible"])?)) {
            return Ok(Undefined);
        }
        let value = Number(f64::from(u.int(if u.truth(offer) {
            Number(0.0)
        } else {
            u.get(context, "value")?
        })));
        let frame = Number(f64::from(u.int(if u.equals(value, Number(0.0)) {
            Number(1.0)
        } else {
            Number(2.0)
        })));
        if !u.equals(u.path(this, &["contextInfo", "currentFrame"])?, frame) {
            u.send(u.get(this, "contextInfo")?, "gotoAndStop", &[frame])?;
        }
        if u.truth(offer) {
            u.set(
                u.path(this, &["contextInfo", "contextText"])?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.get(this, "_artefactOfferKey")?,
                        u.get(this, "_artefactOfferValue")?,
                    ],
                )?,
            )?;
        } else {
            u.set(
                u.path(this, &["contextInfo", "contextText"])?,
                "text",
                u.get(context, "text")?,
            )?;
        }
        if !u.equals(value, Number(0.0)) {
            u.set(
                u.path(this, &["contextInfo", "progress_indicator"])?,
                "width",
                if u.truth(freeze) {
                    u.get(u.class("HUD")?, "FREEZE_BAR_WIDTH")?
                } else {
                    u.plus(
                        u.path(this, &["contextInfo", "contextText", "textWidth"])?,
                        Number(10.0),
                    )
                },
            )?;
            u.send(
                u.path(this, &["contextInfo", "progress_indicator"])?,
                "set_progress",
                &[value],
            )?;
        }
        Ok(Undefined)
    }

    fn on_added_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "onAddedToStage")?,
            ],
        )?;
        u.send(this, "start", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let game = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(game) {
            u.set(u.get(this, "stage")?, "visible", Flag(false))?;
        }
        u.send(this, "init", &[])?;
        u.send(this, "setlayout", &[])?;
        u.send(this, "placeMinimap", &[])?;
        u.send(this, "onResize", &[Null])?;
        if u.truth(game) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onInitRender")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn show_tutorial_slide(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn create_bitmap_data(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        _ = u.construct(u.class("BitmapData")?, &[Number(256.0), Number(256.0)])?;
        Ok(Undefined)
    }

    fn on_init_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onInitRender")?,
            ],
        )?;
        u.set(u.get(this, "stage")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn init_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.get(
            u.path(outer, &["$this", "progress_indicator"])?,
            "match_time_2_tdm",
        )
    }

    fn init_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let bitmap_data = args.first().copied().unwrap_or(Null);

        let new_bitmap_data = u.send(bitmap_data, "clone", &[])?;
        let rc = Number((1.0) / (3.0));
        let gc = Number((1.0) / (3.0));
        let bc = Number((1.0) / (3.0));
        let filter = u.construct(
            u.class("ColorMatrixFilter")?,
            &[u.list(&[
                rc,
                gc,
                bc,
                Number(0.0),
                Number(0.0),
                rc,
                gc,
                bc,
                Number(0.0),
                Number(0.0),
                rc,
                gc,
                bc,
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Number(1.0),
                Number(0.0),
            ])],
        )?;
        u.send(
            new_bitmap_data,
            "applyFilter",
            &[
                new_bitmap_data,
                u.get(new_bitmap_data, "rect")?,
                u.construct(u.class("Point")?, &[])?,
                filter,
            ],
        )?;
        Ok(new_bitmap_data)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);

        let mut index: Value;
        let mut icon: Value;
        let mut new_icon: Value;
        let make_grayscale = Null;

        let style = u.construct(u.class("StyleSheet")?, &[])?;
        let mut style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#b3ea97"))?;
        u.send(style, "setStyle", &[u.text("current"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#079DD5"))?;
        u.send(style, "setStyle", &[u.text("blue"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#D79342"))?;
        u.send(style, "setStyle", &[u.text("yellow"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#5b6261"))?;
        u.send(style, "setStyle", &[u.text("gray"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#F2C98F"))?;
        u.send(style, "setStyle", &[u.text("beige"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#4A4C4B"))?;
        u.send(style, "setStyle", &[u.text("descr"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#FEE2B2"))?;
        u.send(style, "setStyle", &[u.text("highlight"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#e9b838"))?;
        u.send(style, "setStyle", &[u.text("gold"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#FEE2B2"))?;
        u.send(style, "setStyle", &[u.text("beige_bright"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#5b6261"))?;
        u.set(style_object, "size", Number(2.0))?;
        u.set(style_object, "fontSize", Number(2.0))?;
        u.send(style, "setStyle", &[u.text("small"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#5c7d47"))?;
        u.send(style, "setStyle", &[u.text("green"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#cf4242"))?;
        u.send(style, "setStyle", &[u.text("red"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#BCCBCB"))?;
        u.send(style, "setStyle", &[u.text("white"), style_object])?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#8B8B8B"))?;
        u.send(style, "setStyle", &[u.text("gray_highlight"), style_object])?;
        u.set(u.class("MainScene")?, "textStyleSheet", style)?;
        u.set(
            u.get(this, "effectContainer")?,
            "mouseEnabled",
            u.set(
                u.get(this, "effectContainer")?,
                "mouseChildren",
                Flag(false),
            )?,
        )?;
        u.send(
            u.get(this, "stage")?,
            "addChildAt",
            &[
                u.get(this, "effectContainer")?,
                u.send(u.get(this, "stage")?, "getChildIndex", &[this])?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addChildAt",
            &[
                u.get(this, "deathEyes")?,
                u.send(u.get(this, "stage")?, "getChildIndex", &[this])?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addChildAt",
            &[
                u.get(this, "roundFade")?,
                u.send(u.get(this, "stage")?, "getChildIndex", &[this])?,
            ],
        )?;
        u.set(
            this,
            "_keptLayer",
            u.construct(
                u.class("survarium.controls.KeptLayer")?,
                &[this, u.get(this, "keepLaidOut")?],
            )?,
        )?;
        u.set(
            this,
            "_forcedView",
            u.construct(
                u.class("survarium.controls.ForcedView")?,
                &[
                    u.get(this, "_keptLayer")?,
                    u.get(this, "keptWhenForced")?,
                    u.get(this, "keptOnTab")?,
                    u.get(this, "keptWhileTyping")?,
                    u.get(this, "holdChatHistory")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_roomHistory",
            u.construct(
                u.class("survarium.chat.RoomHistory")?,
                &[u.get(this, "showRoomLine")?],
            )?,
        )?;
        u.send(this, "followRoomHistory", &[])?;
        u.send(
            u.get(this, "stage")?,
            "addChildAt",
            &[
                u.get(this, "_keptLayer")?,
                u.plus(
                    u.send(u.get(this, "stage")?, "getChildIndex", &[this])?,
                    Number(1.0),
                ),
            ],
        )?;
        u.set(this, "_stageLayer", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "_stageLayer")?, "name", u.text("stageLayer"))?;
        u.base_send(
            this,
            "MovieClip",
            "addChild",
            &[u.get(this, "_stageLayer")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "hitmarkContainer")?])?;
        u.set(
            this,
            "playerInfo",
            u.cast(
                u.construct(u.class("HUDPlayerInfo")?, &[])?,
                u.class("MovieClip")?,
            ),
        )?;
        u.set(
            this,
            "hud_overlay",
            u.construct(u.class("SrvHudOverlay")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "hud_overlay")?])?;
        u.set(
            this,
            "damageInd",
            u.construct(u.class("SrvDamageIndicator")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "damageInd")?])?;
        u.send(
            u.get(this, "damageInd")?,
            "setHitmarkContainer",
            &[u.cast(u.get(this, "hitmarkContainer")?, u.class("Sprite")?)],
        )?;
        u.set(
            this,
            "critInd",
            u.path(this, &["playerInfo", "criticalInd"])?,
        )?;
        u.send(
            u.get(this, "damageInd")?,
            "setCriticalIndicator",
            &[u.get(this, "critInd")?],
        )?;
        u.set(this, "minimap", u.construct(u.class("SrvMinimap")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "minimap")?])?;
        u.set(
            this,
            "oxygen_count",
            u.construct(u.class("SrvOxygenContainer")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "oxygen_count")?])?;
        u.set(
            this,
            "warning_indicator",
            u.construct(u.class("SrvAsyncSymbol")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "warning_indicator")?])?;
        u.set(
            this,
            "quick_slots",
            u.construct(u.class("SrvQuickSlots")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "quick_slots")?])?;
        u.set(
            this,
            "_slotCharge",
            u.construct(u.class("survarium.controls.HoldCharge")?, &[])?,
        )?;
        u.send(
            u.get(this, "quick_slots")?,
            "addChild",
            &[u.get(this, "_slotCharge")?],
        )?;
        u.set(this, "ammoInd", u.path(this, &["playerInfo", "ammoInd"])?)?;
        u.send(this, "addChild", &[u.get(this, "playerInfo")?])?;
        u.set(
            this,
            "questList",
            u.construct(u.class("HudQuestsTileList")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "questList")?])?;
        u.set(
            this,
            "questTaskList",
            u.construct(u.class("HudTasksTileList")?, &[])?,
        )?;
        u.set(
            u.path(this, &["questTaskList", "tileList"])?,
            "visible",
            Flag(false),
        )?;
        u.send(this, "addChild", &[u.get(this, "questTaskList")?])?;
        u.set(u.get(this, "questTaskList")?, "visible", Flag(false))?;
        u.set(this, "chat", u.construct(u.class("SrvGameChat")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "chat")?])?;
        u.set(
            this,
            "combatLog",
            u.construct(u.class("SrvCombatLogList")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "combatLog")?])?;
        u.set(
            this,
            "container_icon",
            u.construct(u.class("SrvContainerSymbol")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "container_icon")?])?;
        u.set(
            this,
            "progress_indicator",
            u.construct(u.class("SrvMatchProgress")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "progress_indicator")?])?;
        u.set(
            this,
            "researchUnits",
            u.construct(u.class("survarium.controls.ResearchUnits")?, &[])?,
        )?;
        u.set(u.get(this, "researchUnits")?, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "researchUnits")?])?;
        u.set(
            this,
            "huntRow",
            u.construct(
                u.class("survarium.modes.ArtefactHuntRow")?,
                &[
                    u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?,
                    u.get(
                        u.construct(u.class("SrvContextInfoPregame")?, &[])?,
                        "contextText",
                    )?,
                    u.bind(scope, init_callback),
                ],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "huntRow")?])?;
        u.set(
            this,
            "catchRow",
            u.construct(
                u.class("survarium.modes.CatchBatteryRow")?,
                &[u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "catchRow")?])?;
        u.set(
            this,
            "voiceSpeakers",
            u.construct(u.class("survarium.controls.VoiceSpeakers")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "voiceSpeakers")?])?;
        u.set(
            this,
            "pregameInfo",
            u.construct(u.class("SrvContextInfoPregame")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "pregameInfo")?])?;
        u.send(
            u.path(this, &["pregameInfo", "premiumMembers", "parent"])?,
            "removeChild",
            &[u.path(this, &["pregameInfo", "premiumMembers"])?],
        )?;
        u.set(
            this,
            "_modeNotice",
            u.construct(
                u.class("survarium.modes.ModeNotice")?,
                &[u.path(this, &["pregameInfo", "contextText"])?],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_modeNotice")?])?;
        u.set(
            this,
            "_allyHeader",
            u.construct(
                u.class("survarium.modes.FactionHeader")?,
                &[u.path(this, &["pregameInfo", "contextText"])?],
            )?,
        )?;
        u.set(
            this,
            "_enemyHeader",
            u.construct(
                u.class("survarium.modes.FactionHeader")?,
                &[u.path(this, &["pregameInfo", "contextText"])?],
            )?,
        )?;
        u.set(
            this,
            "damageDebug",
            u.construct(u.class("SrvDebugDamage")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "damageDebug")?])?;
        u.set(u.get(this, "damageDebug")?, "visible", Flag(false))?;
        u.set(
            this,
            "crosshair",
            u.construct(u.class("SrvCrosshair")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "crosshair")?])?;
        u.set(
            this,
            "_aimCharge",
            u.construct(u.class("survarium.controls.HoldCharge")?, &[])?,
        )?;
        u.send(
            u.get(this, "crosshair")?,
            "addChild",
            &[u.get(this, "_aimCharge")?],
        )?;
        u.set(
            this,
            "connectionInfo",
            u.construct(u.class("SrvWarningMessage")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "connectionInfo")?])?;
        u.set(
            this,
            "contextInfo3",
            u.construct(u.class("SrvContextMessage3")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "contextInfo3")?])?;
        u.set(
            this,
            "_message",
            u.construct(
                u.class("survarium.controls.ShortMessage")?,
                &[u.get(this, "contextInfo3")?],
            )?,
        )?;
        u.set(
            this,
            "_freezeNotice",
            u.construct(
                u.class("survarium.controls.ShortMessage")?,
                &[u.construct(u.class("SrvContextMessage3")?, &[])?],
            )?,
        )?;
        u.send(
            this,
            "addChild",
            &[u.path(this, &["_freezeNotice", "clip"])?],
        )?;
        u.set(
            this,
            "contextInfo2",
            u.construct(u.class("SrvContextMessage")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "contextInfo2")?])?;
        u.set(
            this,
            "contextInfo",
            u.construct(u.class("SrvContextInfo")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "contextInfo")?])?;
        u.set(
            this,
            "player_list",
            u.construct(u.class("SrvPlayerList")?, &[])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "player_list")?])?;
        u.set(
            this,
            "_rowMenu",
            u.construct(
                u.class("survarium.controls.PlayerRowMenu")?,
                &[u.path(this, &["player_list", "players"])?],
            )?,
        )?;
        u.send(
            u.get(this, "player_list")?,
            "addChild",
            &[u.get(this, "_rowMenu")?],
        )?;
        u.set(this, "gameInfo", u.construct(u.class("GameInfo")?, &[])?)?;
        u.send(
            u.get(this, "_stageLayer")?,
            "addChild",
            &[u.get(this, "gameInfo")?],
        )?;
        u.set(u.get(this, "gameInfo")?, "x", Number(20.0))?;
        u.set(u.get(this, "gameInfo")?, "y", Number(8.0))?;
        u.set(
            this,
            "_perfReadout",
            u.construct(u.class("survarium.controls.PerfReadout")?, &[])?,
        )?;
        u.send(
            u.get(this, "_stageLayer")?,
            "addChild",
            &[u.get(this, "_perfReadout")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "_profilePanel")?])?;
        u.send(
            u.path(this, &["_profilePanel", "profileSelector", "tabPage"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "onProfileChanged")?,
            ],
        )?;
        u.send(
            u.path(this, &["_profilePanel", "profileSelector", "tabPage"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                u.get(this, "onProfileChanged")?,
            ],
        )?;
        u.set(
            this,
            "itemDescriptor",
            u.construct(
                u.class("survarium.data.ItemDescriptor")?,
                &[u.text("InventoryItems")],
            )?,
        )?;
        u.send(
            u.get(this, "_itemFactory")?,
            "registerItemDescriptor",
            &[u.get(this, "itemDescriptor")?],
        )?;
        u.set(
            this,
            "_kitPanel",
            u.construct(
                u.class("survarium.player.KitPanel")?,
                &[u.get(this, "_itemFactory")?],
            )?,
        )?;
        u.send(
            u.get(this, "_profilePanel")?,
            "addChild",
            &[u.get(this, "_kitPanel")?],
        )?;
        u.set(u.get(this, "_kitPanel")?, "y", Number((4.0) - (252.0)))?;
        u.set(
            this,
            "tabMinimap",
            u.path(this, &["player_list", "minimap"])?,
        )?;
        u.set(u.get(this, "tabMinimap")?, "centerPlayer", Flag(false))?;
        u.send(
            u.get(this, "minimap")?,
            "addEventListener",
            &[u.text("minimapMapLoaded"), u.get(this, "onMinimapLoaded")?],
        )?;
        u.send(
            u.get(this, "tabMinimap")?,
            "addEventListener",
            &[u.text("minimapMapLoaded"), u.get(this, "onMinimapLoaded")?],
        )?;
        let v_icon_container = u.construct(
            u.class("survarium.data.IconContainer")?,
            &[
                u.text("inventoryitems"),
                Number(171.0),
                Number(83.0),
                u.construct(u.class("hudItems")?, &[])?,
                Flag(true),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "quick_slots")?,
            "registerIconContainer",
            &[v_icon_container],
        )?;
        let gray_bitmaps = u.construct(u.class("Dictionary")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, Number(10.0), Comparison::Less) {
            u.iteration()?;
            index = Number(f64::from(u.int(i) as u32));
            icon = u.send(v_icon_container, "getIcon", &[index])?;
            new_icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
            u.send(
                new_icon,
                "loadImage",
                &[u.construct(
                    u.class("Bitmap")?,
                    &[u.call(make_grayscale, &[u.path(icon, &["bitmap", "bitmapData"])?])?],
                )?],
            )?;
            u.put(gray_bitmaps, index, new_icon)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        i = Number(f64::from(u.int(Number(28.0)) as u32));
        while u.compare(
            i,
            u.plus(
                u.get(u.class("survarium.controls.QuickSlots")?, "SRP_FIRST_CELL")?,
                u.path(
                    u.class("survarium.controls.QuickSlots")?,
                    &["SRP_HUD_ICONS", "length"],
                )?,
            ),
            Comparison::Less,
        ) {
            u.iteration()?;
            index = Number(f64::from(u.int(i) as u32));
            icon = u.send(v_icon_container, "getIcon", &[index])?;
            new_icon = u.construct(u.class("survarium.core.Icon")?, &[])?;
            u.send(
                new_icon,
                "loadImage",
                &[u.construct(
                    u.class("Bitmap")?,
                    &[u.call(make_grayscale, &[u.path(icon, &["bitmap", "bitmapData"])?])?],
                )?],
            )?;
            u.put(gray_bitmaps, index, new_icon)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(u.get(this, "quick_slots")?, "setGrayIcons", &[gray_bitmaps])?;
        u.set(u.get(this, "pregameInfo")?, "visible", Flag(false))?;
        u.send(this, "show_profiles_selector", &[Flag(false)])?;
        u.send(this, "show_quests_progress", &[Flag(false)])?;
        u.send(this, "show_ammo", &[Flag(false)])?;
        u.send(this, "show_slots", &[Flag(false)])?;
        u.send(this, "show_game_info", &[Flag(false)])?;
        u.send(this, "show_crosshair", &[Flag(false)])?;
        u.send(this, "show_player_list", &[Flag(false)])?;
        u.send(this, "show_oxygen", &[Flag(false)])?;
        u.send(this, "show_stamina", &[Flag(false)])?;
        u.set(u.get(this, "contextInfo")?, "visible", Flag(true))?;
        u.set(u.get(this, "contextInfo2")?, "visible", Flag(false))?;
        u.set(u.get(this, "connectionInfo")?, "visible", Flag(false))?;
        u.send(u.get(this, "connectionInfo")?, "stop", &[])?;
        u.send(u.get(this, "damageInd")?, "setHP", &[Number(100.0)])?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleX",
            Number((u.number(u.get(this, "stageWidth")?)) / (1280.0)),
        )?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleY",
            Number((u.number(u.get(this, "stageHeight")?)) / (720.0)),
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onResize")?,
            ],
        )?;
        u.set(u.get(this, "container_icon")?, "visible", Flag(false))?;
        u.put(
            u.get(this, "effects")?,
            u.get(this, "BLOOD_EFFECT")?,
            u.class("BloodEffect")?,
        )?;
        u.put(
            u.get(this, "effects")?,
            u.get(this, "BLOOD_DRIP1")?,
            u.class("Blood_drip1")?,
        )?;
        u.put(
            u.get(this, "effects")?,
            u.get(this, "BLOOD_DRIP2")?,
            u.class("Blood_drip2")?,
        )?;
        u.put(
            u.get(this, "effects")?,
            u.get(this, "BLOOD_DRIP3")?,
            u.class("Blood_drip3")?,
        )?;
        u.put(
            u.get(this, "effects")?,
            u.get(this, "GRENADE_EFFECT")?,
            u.class("GrenadeEffect")?,
        )?;
        _ = u.bind(scope, init_callback_2);
        let text_field = u.path(this, &["contextInfo", "textPoints"])?;
        u.set(text_field, "text", u.text(""))?;
        u.send(
            u.get(this, "_pointsTimer")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "removePoints")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_profile_changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let index: Value;
        let enabled: Value;
        if u.is(
            u.get(e, "target")?,
            u.class("scaleform.clik.controls.Button")?,
        ) {
            if u.equals(
                u.get(e, "type")?,
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
            ) {
                u.send(u.get(this, "_kitPanel")?, "hide", &[])?;
            } else {
                index = Number(f64::from(u.int(u.path(e, &["target", "data", "index"])?)));
                enabled = Flag(u.truth(u.path(e, &["target", "enabled"])?));
                if u.truth(enabled) {
                    u.send(
                        u.get(this, "_kitPanel")?,
                        "show",
                        &[
                            index,
                            u.send(
                                u.path(this, &["_profilePanel", "profileSelector"])?,
                                "getProfileData",
                                &[index],
                            )?,
                        ],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn select_player_profile(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.path(this, &["_profilePanel", "profileSelector"])?,
            "selectProfile",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn select_kit_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let typing = Flag(u.truth({
            let test = u.get(this, "_chatTyping")?;
            if u.truth(test) {
                test
            } else {
                {
                    let test = {
                        let test = {
                            let test = u.get(this, "chat")?;
                            if !u.truth(test) {
                                test
                            } else {
                                u.path(this, &["chat", "text_inpput"])?
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.path(this, &["stage", "focus"])?.missing())
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(
                            u.path(this, &["stage", "focus"])?,
                            u.path(this, &["chat", "text_inpput", "textField"])?,
                        ))
                    }
                }
            }
        }));
        if (!(u.truth(u.path(this, &["_profilePanel", "visible"])?))) || (u.truth(typing)) {
            return Ok(Undefined);
        }
        u.send(
            u.path(this, &["_profilePanel", "profileSelector"])?,
            "pickByKey",
            &[index],
        )?;
        Ok(Undefined)
    }

    fn hide_interface(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hidden = Flag(u.truth(Value::arg(args, 0)));
        if (u.truth(u.get(this, "_forcedView")?))
            && (u.truth(u.path(this, &["_forcedView", "forced"])?))
        {
            return Ok(Undefined);
        }
        u.send(this, "setInterfaceHidden", &[hidden])?;
        Ok(Undefined)
    }

    fn set_interface_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hidden = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_interfaceHidden", hidden)?;
        u.set(this, "visible", Flag(!(u.truth(hidden))))?;
        Ok(Undefined)
    }

    fn interface_hidden(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_interfaceHidden")?)))
    }

    fn show_room_line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "chat")?, "addRoomLine", &[value])?;
        Ok(Undefined)
    }

    fn on_room_history_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_roomHistory")?,
            "update",
            &[
                u.builtin(Builtin::Time, &[])?,
                {
                    let test = Flag(!u.get(this, "chat")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.send(u.get(this, "chat")?, "introductionReady", &[])?
                    }
                },
                if !u.get(this, "chat")?.missing() {
                    u.path(this, &["chat", "send_function"])?
                } else {
                    Null
                },
            ],
        )?;
        u.send(this, "followRoomHistory", &[])?;
        Ok(Undefined)
    }

    fn follow_room_history(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["_roomHistory", "pending"])?) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onRoomHistoryFrame")?,
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onRoomHistoryFrame")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_introduction_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_modeNotice")?,
            "update",
            &[u.builtin(Builtin::Time, &[])?, Flag(false), {
                let test = Flag(!u.get(this, "pregameInfo")?.missing());
                if !u.truth(test) {
                    test
                } else {
                    u.path(this, &["pregameInfo", "visible"])?
                }
            }],
        )?;
        u.send(this, "followModeNotice", &[])?;
        Ok(Undefined)
    }

    fn under_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut bottom = Number(u.number(
            if (!u.get(this, "pregameInfo")?.missing())
                && (u.truth(u.path(this, &["pregameInfo", "visible"])?))
            {
                u.get(
                    u.send(u.get(this, "pregameInfo")?, "getBounds", &[this])?,
                    "bottom",
                )?
            } else {
                Number(0.0)
            },
        ));
        let timer = u.cast(u.send(this, "matchTime", &[])?, u.class("DisplayObject")?);
        if !timer.missing() {
            bottom = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    bottom,
                    u.get(u.send(timer, "getBounds", &[this])?, "bottom")?,
                ],
            )?));
        }
        let row = u.cast(u.send(this, "topRow", &[])?, u.class("DisplayObject")?);
        if (!row.missing()) && (u.truth(u.get(row, "visible")?)) {
            bottom = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[bottom, u.get(u.send(row, "getBounds", &[this])?, "bottom")?],
            )?));
        }
        Ok(Number(u.number(bottom)))
    }

    fn follow_mode_notice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["_modeNotice", "shown"])?)) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onIntroductionFrame")?,
                ],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_modeNotice")?,
            "place",
            &[u.get(this, "stageWidth")?, u.send(this, "underTimer", &[])?],
        )?;
        if (u.compare(
            u.send(this, "modeNoticeFloor", &[])?,
            u.get(this, "_messagesFloor")?,
            Comparison::Greater,
        )) && ((!u.path(this, &["_message", "text"])?.missing())
            || (!u.path(this, &["_freezeNotice", "text"])?.missing()))
        {
            u.send(this, "placeShortMessages", &[])?;
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onIntroductionFrame")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn mode_notice(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        u.send(u.get(this, "_modeNotice")?, "tell", &[shown])?;
        Ok(Undefined)
    }

    fn force_interface_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let forced = Flag(u.truth(Value::arg(args, 0)));
        let faction_wars = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        u.set(u.get(this, "_forcedView")?, "forced", forced)?;
        u.send(this, "showScores", &[])?;
        u.send(this, "setInterfaceHidden", &[forced])?;
        u.set(
            u.get(this, "minimap")?,
            "factionWars",
            u.set(u.get(this, "tabMinimap")?, "factionWars", faction_wars)?,
        )?;
        u.send(
            u.get(this, "_modeNotice")?,
            "cancel",
            &[if u.truth(faction_wars) {
                u.text("blackout")
            } else {
                u.text("faction_wars")
            }],
        )?;
        if u.truth(forced) {
            u.send(
                u.get(this, "_modeNotice")?,
                "begin",
                &[if u.truth(faction_wars) {
                    u.text("faction_wars")
                } else {
                    u.text("blackout")
                }],
            )?;
        } else {
            u.send(u.get(this, "_modeNotice")?, "cancel", &[u.text("blackout")])?;
        }
        u.send(this, "followModeNotice", &[])?;
        u.send(this, "set_pregame", &[u.get(this, "_pregameText")?])?;
        u.set(this, "_warTeams", Null)?;
        u.send(this, "showTeamFactions", &[])?;
        Ok(Undefined)
    }

    fn srp_faction_wars_teams(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team0 = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let team1 = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(
            this,
            "_warTeams",
            u.list(&[
                u.send(u.class("survarium.modes.WarFaction")?, "of", &[team0])?,
                u.send(u.class("survarium.modes.WarFaction")?, "of", &[team1])?,
            ]),
        )?;
        u.send(this, "showTeamFactions", &[])?;
        Ok(Undefined)
    }

    fn show_team_factions(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let at: Value;

        let selector = u.path(this, &["_profilePanel", "profileSelector"])?;
        let ours = Number(f64::from(u.int(
            if (u.truth(u.path(this, &["minimap", "factionWars"])?))
                && (!u.get(this, "_warTeams")?.missing())
            {
                u.get(selector, "factionId")?
            } else {
                Number(0.0)
            },
        )));
        let mut theirs = Number(0.0);
        if !u.equals(ours, Number(0.0)) {
            at = Number(f64::from(u.int(u.send(
                u.get(this, "_warTeams")?,
                "indexOf",
                &[ours],
            )?)));
            theirs = Number(f64::from(u.int(if u.equals(at, Number(-1.0)) {
                Number(0.0)
            } else {
                Number(f64::from(u.int(u.at(
                    u.get(this, "_warTeams")?,
                    Number((1.0) - (u.number(at))),
                )?)))
            })));
        }
        let headed = Flag(!u.equals(theirs, Number(0.0)));
        u.send(
            u.get(this, "_allyHeader")?,
            "show",
            &[if u.truth(headed) { ours } else { Number(0.0) }],
        )?;
        u.send(
            u.get(this, "_enemyHeader")?,
            "show",
            &[if u.truth(headed) { theirs } else { Number(0.0) }],
        )?;
        u.send(
            u.path(this, &["player_list", "players"])?,
            "headColumns",
            &[u.get(this, "_allyHeader")?, u.get(this, "_enemyHeader")?],
        )?;
        Ok(Undefined)
    }

    fn interface_forced(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["_forcedView", "forced"])?)))
    }

    fn kept_when_forced(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.list(&[
            u.get(this, "pregameInfo")?,
            u.get(this, "contextInfo")?,
            u.get(this, "_modeNotice")?,
        ]))
    }

    fn kept_on_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["_profilePanel", "visible"])?) {
            return Ok(u.list(&[
                u.send(this, "matchTime", &[])?,
                u.get(this, "chat")?,
                u.get(this, "voiceSpeakers")?,
                u.get(this, "player_list")?,
                u.get(this, "_profilePanel")?,
            ]));
        }
        Ok(u.list(&[
            u.get(this, "playerInfo")?,
            u.get(this, "quick_slots")?,
            u.send(this, "matchTime", &[])?,
            u.get(this, "chat")?,
            u.get(this, "voiceSpeakers")?,
            u.get(this, "player_list")?,
        ]))
    }

    fn kept_while_typing(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.list(&[u.get(this, "chat")?]))
    }

    fn hold_chat_history(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hold = Flag(u.truth(Value::arg(args, 0)));
        if (!(u.truth(u.get(this, "chat")?)))
            || (!(u.truth(u.path(this, &["chat", "messageContainer"])?)))
        {
            return Ok(Undefined);
        }
        if u.truth(hold) {
            u.send(
                u.path(this, &["chat", "messageContainer"])?,
                "showLastMessages",
                &[],
            )?;
            u.send(
                u.path(this, &["chat", "messageContainer"])?,
                "stopHideout",
                &[],
            )?;
        } else {
            u.send(
                u.path(this, &["chat", "messageContainer"])?,
                "resumeHideout",
                &[],
            )?;
        }
        Ok(Undefined)
    }

    fn keep_laid_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Value::arg(args, 0);
        if ((!u.get(this, "layout")?.missing()) && (u.is(part, u.class("Sprite")?)))
            && (!u
                .at(u.cast(part, u.class("Sprite")?), u.text("layoutData"))?
                .missing())
        {
            u.send(
                u.get(this, "layout")?,
                "manage",
                &[u.cast(part, u.class("Sprite")?)],
            )?;
        }
        Ok(Undefined)
    }

    fn add_child(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let child = Value::arg(args, 0);
        u.base_send(this, "MovieClip", "addChild", &[child])?;
        u.send(this, "keepStageLayerOnTop", &[])?;
        Ok(child)
    }

    fn add_child_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let child = Value::arg(args, 0);
        let index = Number(f64::from(u.int(Value::arg(args, 1))));
        u.base_send(this, "MovieClip", "addChildAt", &[child, index])?;
        u.send(this, "keepStageLayerOnTop", &[])?;
        Ok(child)
    }

    fn set_child_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let child = Value::arg(args, 0);
        let index = Number(f64::from(u.int(Value::arg(args, 1))));
        u.base_send(this, "MovieClip", "setChildIndex", &[child, index])?;
        u.send(this, "keepStageLayerOnTop", &[])?;
        Ok(Undefined)
    }

    fn keep_stage_layer_on_top(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((!u.get(this, "_stageLayer")?.missing())
            && (u.equals(u.path(this, &["_stageLayer", "parent"])?, this)))
            && (!u.equals(
                u.send(this, "getChildIndex", &[u.get(this, "_stageLayer")?])?,
                Number((u.number(u.get(this, "numChildren")?)) - (1.0)),
            ))
        {
            u.base_send(
                this,
                "MovieClip",
                "setChildIndex",
                &[
                    u.get(this, "_stageLayer")?,
                    Number((u.number(u.get(this, "numChildren")?)) - (1.0)),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn place_effects(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let place = u.construct(
            u.class("Matrix")?,
            &[
                Number((u.number(u.get(this, "stageWidth")?)) / (1280.0)),
                Number(0.0),
                Number(0.0),
                Number((u.number(u.get(this, "stageHeight")?)) / (720.0)),
                Number(0.0),
                Number(0.0),
            ],
        )?;
        u.send(place, "concat", &[u.path(this, &["transform", "matrix"])?])?;
        u.set(
            u.path(this, &["effectContainer", "transform"])?,
            "matrix",
            place,
        )?;
        Ok(Undefined)
    }

    fn setup_player_profiles(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut i: Value;
        if u.truth(value) {
            i = Number(0.0);
            while u.compare(i, u.get(value, "length")?, Comparison::Less) {
                u.iteration()?;
                u.set(
                    u.at(value, i)?,
                    "enabled",
                    Flag(u.equals(u.get(u.at(value, i)?, "state")?, Number(0.0))),
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        u.send(
            u.path(this, &["_profilePanel", "profileSelector"])?,
            "setupProfiles",
            &[value],
        )?;
        u.set(
            u.get(this, "_kitPanel")?,
            "x",
            u.plus(
                u.path(this, &["_profilePanel", "profileSelector", "x"])?,
                Number(
                    (((u.number(if u.truth(value) {
                        u.get(value, "length")?
                    } else {
                        Number(0.0)
                    })) * (187.0))
                        - (632.0))
                        / (2.0),
                ),
            ),
        )?;
        if u.truth(u.path(this, &["minimap", "factionWars"])?) {
            u.send(this, "set_pregame", &[u.get(this, "_pregameText")?])?;
        }
        u.send(this, "showTeamFactions", &[])?;
        Ok(Undefined)
    }

    fn srp_kit_preview(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kit = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let pockets = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let containers = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let own = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let artefacts = u.list(args.get(4..).unwrap_or_default());
        u.send(
            u.get(this, "_kitPanel")?,
            "preview",
            &[kit, pockets, containers, own, artefacts],
        )?;
        Ok(Undefined)
    }

    fn toggle_minimap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "indexOfLevel",
            Number((u.number(u.get(this, "indexOfLevel")?)) + 1.0),
        )?;
        if u.equals(u.get(this, "indexOfLevel")?, Number(7.0)) {
            u.set(this, "indexOfLevel", Number(1.0))?;
        }
        u.send(
            this,
            "set_minimap_props",
            &[u.record(&[(
                "map",
                u.plus(
                    u.text("level_0"),
                    u.send(u.get(this, "indexOfLevel")?, "toString", &[])?,
                ),
            )])],
        )?;
        Ok(Undefined)
    }

    fn set_localization_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "setData",
            &[value],
        )?;
        u.send(this, "refresh_context", &[])?;
        u.send(this, "set_pregame", &[u.get(this, "_pregameText")?])?;
        Ok(Undefined)
    }

    fn show_profiles_selector(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "_profilePanel")?, "visible", value)?;
        u.send(u.get(this, "_kitPanel")?, "hide", &[])?;
        u.send(this, "refresh_context", &[])?;
        u.send(u.get(this, "_forcedView")?, "refresh", &[])?;
        Ok(Undefined)
    }

    fn set_game_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let fps = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let latency = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let low_fps = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        let low_latenxy = Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false))));
        u.send(this, "updateStatsWarning", &[state])?;
        u.send(this, "set_fps_stats", &[fps, low_fps])?;
        u.send(this, "set_latency_stats", &[latency, low_latenxy])?;
        Ok(Undefined)
    }

    fn set_fps_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let is_low = Flag(u.truth(Value::arg(args, 1)));
        let color: Value;
        let text_field_fps: Value;
        if !u.equals(u.get(this, "_fps")?, value) {
            u.set(this, "_fps", value)?;
            text_field_fps = u.path(this, &["gameInfo", "container", "textFieldFps"])?;
            color = Number(f64::from(u.int(if u.truth(is_low) {
                Number(16711680.0)
            } else {
                Number(16777215.0)
            }) as u32));
            if !u.equals(u.get(text_field_fps, "textColor")?, color) {
                u.set(text_field_fps, "textColor", color)?;
            }
            u.set(
                text_field_fps,
                "text",
                u.send(u.get(this, "_fps")?, "toString", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_latency_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let is_low = Flag(u.truth(Value::arg(args, 1)));
        let color: Value;
        let text_field_ping: Value;
        if !u.equals(u.get(this, "_latency")?, value) {
            u.set(this, "_latency", value)?;
            text_field_ping = u.path(this, &["gameInfo", "container", "textFieldPing"])?;
            color = Number(f64::from(u.int(if u.truth(is_low) {
                Number(16711680.0)
            } else {
                Number(16777215.0)
            }) as u32));
            if !u.equals(u.get(text_field_ping, "textColor")?, color) {
                u.set(text_field_ping, "textColor", color)?;
            }
            u.set(
                text_field_ping,
                "text",
                u.send(u.get(this, "_latency")?, "toString", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn update_stats_warning(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let frame = Number(f64::from(u.int(state) as u32));
        if !u.equals(u.path(this, &["gameInfo", "icon", "currentFrame"])?, frame) {
            u.send(
                u.path(this, &["gameInfo", "icon"])?,
                "gotoAndStop",
                &[frame],
            )?;
        }
        Ok(Undefined)
    }

    fn set_quests_alpha(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(u.get(this, "questList")?, "alpha", value)?;
        Ok(Undefined)
    }

    fn set_minimap_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(
            this,
            "_minimapPosition",
            u.send(
                u.class("survarium.constants.MinimapPosition")?,
                "parse",
                &[value],
            )?,
        )?;
        u.send(this, "placeMinimap", &[])?;
        Ok(Undefined)
    }

    fn place_minimap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "_minimapPosition")?, Number(2.0)) {
            u.set(
                u.path(this, &["minimap", "layoutData"])?,
                "alignV",
                if u.equals(u.get(this, "_minimapPosition")?, Number(0.0)) {
                    u.text("top")
                } else {
                    u.text("bottom")
                },
            )?;
            u.set(
                u.path(this, &["minimap", "layoutData"])?,
                "offsetV",
                if u.equals(u.get(this, "_minimapPosition")?, Number(0.0)) {
                    Number(36.0)
                } else {
                    Number(-36.0)
                },
            )?;
            if u.truth(u.get(this, "layout")?) {
                u.send(u.get(this, "layout")?, "reflow", &[])?;
            }
        }
        u.set(u.get(this, "minimap")?, "visible", {
            let test = u.path(this, &["minimap", "hasMap"])?;
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "_minimapPosition")?, Number(2.0)))
            }
        })?;
        u.set(
            u.get(this, "minimap")?,
            "held",
            Flag(u.equals(u.get(this, "_minimapPosition")?, Number(2.0))),
        )?;
        u.set(
            u.get(this, "tabMinimap")?,
            "visible",
            u.path(this, &["tabMinimap", "hasMap"])?,
        )?;
        Ok(Undefined)
    }

    fn on_minimap_loaded(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "placeMinimap", &[])?;
        Ok(Undefined)
    }

    fn set_quests_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut obj_tasks: Value;
        let mut lt: Value;
        let mut str: Value;
        let mut j: Value;
        let list = u.cast(
            u.path(this, &["questList", "tileList"])?,
            u.class("scaleform.clik.controls.TileList")?,
        );
        let list_tasks = u.cast(
            u.path(this, &["questTaskList", "tileList"])?,
            u.class("scaleform.clik.controls.TileList")?,
        );
        let size = Number(u.number(u.plus(
            Number((u.number(u.get(value, "length")?)) * (u.number(u.get(list, "rowHeight")?))),
            Number(10.0),
        )));
        u.set(list, "height", size)?;
        u.set(list, "width", u.get(list, "columnWidth")?)?;
        u.set(
            list,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[value])?,
        )?;
        u.send(list, "validateNow", &[])?;
        let tasks = u.construct(u.class("Array")?, &[])?;
        let l = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            obj_tasks = u.get(u.at(value, i)?, "tasks")?;
            if obj_tasks.missing() {
                u.send(tasks, "push", &[u.text("")])?;
            } else {
                lt = Number(f64::from(u.int(u.get(obj_tasks, "length")?) as u32));
                str = u.text("");
                j = Number(0.0);
                while u.compare(j, lt, Comparison::Less) {
                    u.iteration()?;
                    str = u.coerce(
                        u.plus(str, u.get(u.at(obj_tasks, j)?, "text")?),
                        Kind::String,
                    );
                    if !u.equals(u.plus(j, Number(1.0)), lt) {
                        str = u.coerce(
                            u.plus(
                                str,
                                u.send(
                                    u.class("survarium.Util")?,
                                    "styledChar",
                                    &[u.text("\x0a   \x0a"), u.text("small")],
                                )?,
                            ),
                            Kind::String,
                        );
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
                u.send(tasks, "push", &[str])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(list_tasks, "height", size)?;
        u.set(
            list_tasks,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[tasks])?,
        )?;
        u.set(
            list_tasks,
            "visible",
            Flag(u.compare(u.get(tasks, "length")?, Number(0.0), Comparison::Greater)),
        )?;
        u.send(list_tasks, "validateNow", &[])?;
        u.set(
            u.path(this, &["combatLog", "layoutData"])?,
            "offsetV",
            u.add(&[
                u.path(this, &["questList", "layoutData", "offsetV"])?,
                size,
                Number(20.0),
            ]),
        )?;
        if u.truth(u.get(this, "layout")?) {
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        }
        Ok(Undefined)
    }

    fn show_quests_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "questList")?, "visible", value)?;
        Ok(Undefined)
    }

    fn setlayout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let border_offset = Number(f64::from(u.int(Number(56.0)) as u32));
        u.set(
            u.get(this, "warning_indicator")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["warning_indicator", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["warning_indicator", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["warning_indicator", "layoutData"])?,
            "offsetV",
            Number(-180.0),
        )?;
        u.set(
            u.path(this, &["warning_indicator", "layoutData"])?,
            "offsetH",
            Number(-23.0),
        )?;
        u.set(
            u.get(this, "questList")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["questList", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["questList", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["questList", "layoutData"])?,
            "offsetV",
            Number(25.0),
        )?;
        u.set(
            u.path(this, &["questList", "layoutData"])?,
            "offsetH",
            u.plus(Number(-(u.number(border_offset))), Number(100.0)),
        )?;
        u.set(
            u.get(this, "questTaskList")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["questTaskList", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["questTaskList", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["questTaskList", "layoutData"])?,
            "offsetV",
            Number(22.0),
        )?;
        u.set(
            u.path(this, &["questTaskList", "layoutData"])?,
            "offsetH",
            Number((-(u.number(border_offset))) - (70.0)),
        )?;
        u.set(
            u.get(this, "player_list")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["player_list", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["player_list", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["player_list", "layoutData"])?,
            "offsetV",
            Number(-100.0),
        )?;
        u.set(
            u.path(this, &["player_list", "layoutData"])?,
            "offsetH",
            Number(-40.0),
        )?;
        u.set(
            u.get(this, "contextInfo")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["contextInfo", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["contextInfo", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["contextInfo", "layoutData"])?,
            "offsetV",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["contextInfo", "layoutData"])?,
            "offsetH",
            u.add(&[Number(159.0), Number(48.0), Number(82.0)]),
        )?;
        u.set(
            u.get(this, "contextInfo2")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["contextInfo2", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["contextInfo2", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["contextInfo2", "layoutData"])?,
            "offsetV",
            Number((u.number(u.get(this, "stageHeight")?)) / (3.0)),
        )?;
        u.set(
            u.path(this, &["contextInfo2", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "connectionInfo")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["connectionInfo", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["connectionInfo", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["connectionInfo", "layoutData"])?,
            "offsetV",
            Number(145.0),
        )?;
        u.set(
            u.path(this, &["connectionInfo", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "damageDebug")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["damageDebug", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["damageDebug", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["damageDebug", "layoutData"])?,
            "offsetV",
            Number((u.number(u.get(this, "stageHeight")?)) / (4.0)),
        )?;
        u.set(
            u.path(this, &["damageDebug", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "combatLog")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["combatLog", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["combatLog", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["combatLog", "layoutData"])?,
            "offsetV",
            Number(120.0),
        )?;
        u.set(
            u.path(this, &["combatLog", "layoutData"])?,
            "offsetH",
            Number(-(u.number(border_offset))),
        )?;
        u.set(
            u.get(this, "progress_indicator")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["progress_indicator", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["progress_indicator", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["progress_indicator", "layoutData"])?,
            "offsetV",
            Number(56.0),
        )?;
        u.set(
            u.path(this, &["progress_indicator", "layoutData"])?,
            "offsetH",
            Number(230.0),
        )?;
        u.set(
            u.get(this, "minimap")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["minimap", "layoutData"])?,
            "alignH",
            u.text("left"),
        )?;
        u.set(
            u.path(this, &["minimap", "layoutData"])?,
            "offsetH",
            u.plus(border_offset, Number(22.0)),
        )?;
        u.set(
            u.get(this, "container_icon")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["container_icon", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["container_icon", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["container_icon", "layoutData"])?,
            "offsetV",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["container_icon", "layoutData"])?,
            "offsetH",
            Number(-(u.number(border_offset))),
        )?;
        u.set(
            u.get(this, "playerInfo")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["playerInfo", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["playerInfo", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["playerInfo", "layoutData"])?,
            "offsetV",
            Number(-51.0),
        )?;
        u.set(
            u.path(this, &["playerInfo", "layoutData"])?,
            "offsetH",
            u.plus(Number(-(u.number(border_offset))), Number(30.0)),
        )?;
        u.set(
            u.get(this, "pregameInfo")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["pregameInfo", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["pregameInfo", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["pregameInfo", "layoutData"])?,
            "offsetV",
            Number(10.0),
        )?;
        u.set(
            u.path(this, &["pregameInfo", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "oxygen_count")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["oxygen_count", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["oxygen_count", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["oxygen_count", "layoutData"])?,
            "offsetV",
            Number(-20.0),
        )?;
        u.set(
            u.path(this, &["oxygen_count", "layoutData"])?,
            "offsetH",
            Number(5.0),
        )?;
        u.set(
            u.get(this, "quick_slots")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["quick_slots", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["quick_slots", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["quick_slots", "layoutData"])?,
            "offsetV",
            Number(-15.0),
        )?;
        u.set(
            u.path(this, &["quick_slots", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "contextInfo3")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["contextInfo3", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["contextInfo3", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["contextInfo3", "layoutData"])?,
            "offsetV",
            Number((u.number(u.get(this, "stageHeight")?)) / (3.0)),
        )?;
        u.set(
            u.path(this, &["contextInfo3", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["_freezeNotice", "clip"])?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["_freezeNotice", "clip", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["_freezeNotice", "clip", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["_freezeNotice", "clip", "layoutData"])?,
            "offsetV",
            Number(
                ((u.number(u.get(this, "stageHeight")?)) / (100.0))
                    * (u.number(u.get(u.class("HUD")?, "NOTICE_SHIFT")?)),
            ),
        )?;
        u.set(
            u.path(this, &["_freezeNotice", "clip", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "voiceSpeakers")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["voiceSpeakers", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["voiceSpeakers", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["voiceSpeakers", "layoutData"])?,
            "offsetV",
            Number(50.0),
        )?;
        u.set(
            u.path(this, &["voiceSpeakers", "layoutData"])?,
            "offsetH",
            Number(-(u.number(border_offset))),
        )?;
        u.set(
            u.get(this, "chat")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["chat", "layoutData"])?,
            "alignV",
            u.text("bottom"),
        )?;
        u.set(
            u.path(this, &["chat", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["chat", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["chat", "layoutData"])?,
            "offsetV",
            Number(0.0),
        )?;
        u.set(
            this,
            "layout",
            u.construct(u.class("scaleform.clik.layout.Layout")?, &[])?,
        )?;
        u.set(u.get(this, "layout")?, "tiedToStageSize", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "layout")?])?;
        Ok(Undefined)
    }

    fn update_current_player_weapon_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ammo = Value::arg(args, 0);
        let ammo_type = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let queue_size = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let indicator_visible = Flag(u.truth(Value::arg(args, 3)));
        let ammo_size = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        let crosshair_visible = Flag(u.truth(Value::arg(args, 5)));
        let crosshair_size = Number(u.number(Value::arg(args, 6)));
        let selected_index = Number(f64::from(
            u.int(args.get(7).copied().unwrap_or(Number(-1.0))),
        ));
        u.send(u.get(this, "ammoInd")?, "setAmmo", &[ammo])?;
        u.send(u.get(this, "ammoInd")?, "setActiveAmmo", &[ammo_type])?;
        u.send(u.get(this, "ammoInd")?, "setQueueSize", &[queue_size])?;
        u.send(this, "show_ammo", &[indicator_visible])?;
        u.send(u.get(this, "ammoInd")?, "setAmmoClip", &[ammo_size])?;
        u.send(this, "show_crosshair", &[crosshair_visible])?;
        u.send(u.get(this, "crosshair")?, "setCrosshair", &[crosshair_size])?;
        if !u.equals(selected_index, Number(-1.0)) {
            u.send(
                u.get(this, "ammoInd")?,
                "setSelectedAmmo",
                &[selected_index],
            )?;
        } else {
            u.send(u.get(this, "ammoInd")?, "setSelectedAmmo", &[ammo_type])?;
        }
        Ok(Undefined)
    }

    fn add_effect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let effect_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let effect_priority = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let effect = u.construct(u.at(u.get(this, "effects")?, effect_id)?, &[])?;
        u.send(u.get(this, "effectContainer")?, "addChild", &[effect])?;
        u.put(u.get(this, "effectsDict")?, effect_id, effect)?;
        u.send(
            u.get(this, "effectsDepth")?,
            "push",
            &[u.record(&[("depth", effect_priority), ("target", effect_id)])],
        )?;
        u.send(this, "sortEffects", &[])?;
        if u.equals(effect_id, u.get(this, "BLOOD_EFFECT")?) {
            u.send(effect, "gotoAndStop", &[Number(0.0)])?;
            u.set(
                effect,
                "blendMode",
                u.get(u.class("BlendMode")?, "MULTIPLY")?,
            )?;
        } else if u.equals(effect_id, u.get(this, "BLOOD_DRIP1")?) {
            u.set(effect, "x", Number(131.0))?;
            u.set(effect, "y", Number(-241.0))?;
            u.set(
                effect,
                "blendMode",
                u.get(u.class("BlendMode")?, "MULTIPLY")?,
            )?;
        } else if u.equals(effect_id, u.get(this, "BLOOD_DRIP2")?) {
            u.set(effect, "x", Number(589.0))?;
            u.set(effect, "y", Number(-565.0))?;
            u.set(
                effect,
                "blendMode",
                u.get(u.class("BlendMode")?, "MULTIPLY")?,
            )?;
        } else if u.equals(effect_id, u.get(this, "BLOOD_DRIP3")?) {
            u.set(effect, "x", Number(1005.0))?;
            u.set(effect, "y", Number(-365.0))?;
            u.set(
                effect,
                "blendMode",
                u.get(u.class("BlendMode")?, "MULTIPLY")?,
            )?;
        }
        Ok(Undefined)
    }

    fn update_effect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let effect_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let frame_id = Number(u.number(Value::arg(args, 1)));
        if !(u.truth(u.at(u.get(this, "effectsDict")?, effect_id)?)) {
            return Ok(Undefined);
        }

        if u.equals(effect_id, u.get(this, "GRENADE_EFFECT")?)
            || (u.equals(effect_id, u.get(this, "BLOOD_EFFECT")?))
        {
            u.send(
                u.cast(
                    u.at(u.get(this, "effectsDict")?, effect_id)?,
                    u.class("MovieClip")?,
                ),
                "update",
                &[frame_id],
            )?;
        } else {
            u.send(
                u.cast(
                    u.at(u.get(this, "effectsDict")?, effect_id)?,
                    u.class("MovieClip")?,
                ),
                "gotoAndStop",
                &[frame_id],
            )?;
        }
        Ok(Undefined)
    }

    fn remove_effect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let effect_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if !(u.truth(u.at(u.get(this, "effectsDict")?, effect_id)?)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "effectContainer")?,
            "removeChild",
            &[u.cast(
                u.at(u.get(this, "effectsDict")?, effect_id)?,
                u.class("MovieClip")?,
            )],
        )?;
        u.remove(u.get(this, "effectsDict")?, effect_id)?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["effectsDepth", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.get(this, "effectsDepth")?, i)?, "target")?,
                effect_id,
            ) {
                u.send(u.get(this, "effectsDepth")?, "splice", &[i, Number(1.0)])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn show_players_list_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(
            u.get(this, "player_list")?,
            "gotoAndStop",
            &[if u.truth(bool) {
                Number(2.0)
            } else {
                Number(1.0)
            }],
        )?;
        if u.truth(bool) {
            u.set(u.path(this, &["player_list", "btn_exit"])?, "label", label)?;
        }
        Ok(Undefined)
    }

    fn set_online_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let bool = Flag(u.truth(Value::arg(args, 1)));
        u.send(
            u.path(this, &["player_list", "players"])?,
            "set_online_player",
            &[name, bool],
        )?;
        Ok(Undefined)
    }

    fn focus_chat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_chatTyping", bool)?;
        u.send(this, "refresh_context", &[])?;
        if u.truth(u.get(this, "chat")?) {
            u.set(u.get(this, "chat")?, "ignoreFocus", Flag(true))?;
            u.set(u.get(this, "chat")?, "tabChildren", bool)?;
            if u.truth(bool) {
                u.send(u.get(this, "chat")?, "startEnterMessage", &[])?;
            } else {
                u.send(u.get(this, "chat")?, "stopEnterMessage", &[])?;
            }
        }
        u.set(u.get(this, "_forcedView")?, "typing", bool)?;
        Ok(Undefined)
    }

    fn set_friends_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "chat")?, "setPlayers", &[value])?;
        Ok(Undefined)
    }

    fn active_tab_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.send(u.get(this, "chat")?, "activeTabId", &[])?) as u32,
        )))
    }

    fn show_chat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "chat")?, "visible", bool)?;
        Ok(Undefined)
    }

    fn set_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "chat")?, "setMode", &[mode])?;
        Ok(Undefined)
    }

    fn finish_typing_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "chat")?, "submitText", &[])?;
        Ok(Undefined)
    }

    fn focus_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "chat")?, "focusTab", &[id])?;
        Ok(Undefined)
    }

    fn add_chat_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = args.first().copied().unwrap_or(Null);
        if u.truth(value) {
            if u.truth(u.send(u.get(this, "_roomHistory")?, "receive", &[value])?) {
                return Ok(Undefined);
            }
            u.send(u.get(this, "chat")?, "got_message", &[value])?;
        }
        Ok(Undefined)
    }

    fn next_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "chat")?, "nextTab", &[])?;
        Ok(Undefined)
    }

    fn previous_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "chat")?, "prevTab", &[])?;
        Ok(Undefined)
    }

    fn clear_channel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "chat")?, "clearChannel", &[value])?;
        Ok(Undefined)
    }

    fn set_local_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "chat")?, "setLocalPlayer", &[value])?;
        u.send(
            u.path(this, &["player_list", "players"])?,
            "set_local_name",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn add_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.send(u.get(this, "chat")?, "addTab", &[data])?;
        Ok(Undefined)
    }

    fn remove_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "chat")?, "removeTab", &[id])?;
        Ok(Undefined)
    }

    fn set_channels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "chat")?, "setData", &[value])?;
        Ok(Undefined)
    }

    fn start_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let timeout = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(100.0))) as u32,
        ));
        u.set(this, "_lastMessage", value)?;
        if !u.equals(u.get(this, "_timeout")?, Number(-1.0)) {
            u.builtin(Builtin::CancelTimeout, &[u.get(this, "_timeout")?])?;
        }
        u.set(
            this,
            "_timeout",
            u.builtin(Builtin::Timeout, &[u.get(this, "actualInput")?, timeout])?,
        )?;
        Ok(Undefined)
    }

    fn actual_input(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "chat")?,
            "srartMessage",
            &[u.get(this, "_lastMessage")?],
        )?;
        Ok(Undefined)
    }

    fn tab_channel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "chat")?, "tab_channel", &[])?;
        Ok(Undefined)
    }

    fn add_blood_drip(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn srp_hold_charge(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let permille = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let cell = if u.compare(place, Number(6.0), Comparison::Less) {
            u.send(u.get(this, "quick_slots")?, "cellBounds", &[place])?
        } else {
            Null
        };
        u.send(
            u.get(this, "_slotCharge")?,
            "show",
            &[
                cell,
                if !cell.missing() {
                    permille
                } else {
                    Number(0.0)
                },
            ],
        )?;
        u.send(
            u.get(this, "_aimCharge")?,
            "show",
            &[
                Null,
                if cell.missing() {
                    permille
                } else {
                    Number(0.0)
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn set_quick_slot_activity(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let phase = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let remaining = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let duration = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let power = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))) as u32,
        ));
        if (u.truth(u.send(
            u.get(this, "quick_slots")?,
            "setActivity",
            &[slot, phase, remaining, duration, power],
        )?)) && (!(u.truth(u.get(this, "_reflow")?)))
        {
            u.set(this, "_reflow", Flag(true))?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onRender")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn fill_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_p = Value::arg(args, 0);
        if (u.truth(u.send(u.get(this, "quick_slots")?, "fillSlot", &[v_p])?))
            && (!(u.truth(u.get(this, "_reflow")?)))
        {
            u.set(this, "_reflow", Flag(true))?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onRender")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_reflow", Flag(false))?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        Ok(Undefined)
    }

    fn fill_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_p = Value::arg(args, 0);
        u.send(u.get(this, "quick_slots")?, "fillSlots", &[v_p])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_player_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "damageInd")?, "setHP", &[value])?;
        Ok(Undefined)
    }

    fn damage_fill_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "damageDebug")?, "setNames", &[value])?;
        Ok(Undefined)
    }

    fn part_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let hp = Number(u.number(Value::arg(args, 1)));
        let hp_max = Number(u.number(Value::arg(args, 2)));
        let affect = u.coerce(args.get(3).copied().unwrap_or(Null), Kind::String);
        u.send(
            u.get(this, "damageDebug")?,
            "set",
            &[part, hp, hp_max, affect],
        )?;
        Ok(Undefined)
    }

    fn crit_part(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "damageInd")?, "setHP", &[value])?;
        Ok(Undefined)
    }

    fn set_radiation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "damageInd")?, "setRadiation", &[vv])?;
        Ok(Undefined)
    }

    fn show_stamina(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(
            u.path(this, &["playerInfo", "statminaProgress"])?,
            "visible",
            bool,
        )?;
        Ok(Undefined)
    }

    fn set_stamina(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(
            u.path(this, &["playerInfo", "statminaProgress"])?,
            "set_progress",
            &[value],
        )?;
        Ok(Undefined)
    }

    fn set_toxic(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "damageInd")?, "setToxic", &[vv])?;
        Ok(Undefined)
    }

    fn set_bleeding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vv = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "damageInd")?, "setBleeding", &[vv])?;
        Ok(Undefined)
    }

    fn hit_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let direction = Number(u.number(Value::arg(args, 0)));
        let amount = Number(u.number(Value::arg(args, 1)));
        u.send(
            this,
            "on_hit",
            &[u.record(&[("direction", direction), ("amount", amount)])],
        )?;
        Ok(Undefined)
    }

    fn show_radiation_indicator(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn play_radiation_hit(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_radiation_progress(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn add_log_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let description = Value::arg(args, 0);
        u.send(u.get(this, "combatLog")?, "addItem", &[description])?;
        Ok(Undefined)
    }

    fn set_crosshair_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));
        u.send(u.get(this, "crosshair")?, "setCrosshair", &[size])?;
        Ok(Undefined)
    }

    fn set_crosshair_damage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let delay = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(1000.0))) as u32,
        ));
        let killed = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let debug = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "crosshair")?,
            "setDamage",
            &[value, delay, killed, debug],
        )?;
        Ok(Undefined)
    }

    fn crosshair_enemy_hit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));
        let delay = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(1000.0))) as u32,
        ));
        let killed = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let debug = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "crosshair")?,
            "setDamage",
            &[size, delay, killed, debug],
        )?;
        Ok(Undefined)
    }

    fn srp_hud_options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let hit_markers = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let hide_scores = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let hide_crosshair = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let map_names = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let minimap_names = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        u.set(u.get(this, "crosshair")?, "hitMarkers", hit_markers)?;
        u.set(
            this,
            "_scoresHidden",
            Flag(!u.equals(hide_scores, Number(0.0))),
        )?;
        u.send(this, "showScores", &[])?;
        u.set(
            u.get(this, "crosshair")?,
            "crosshairHidden",
            Flag(!u.equals(hide_crosshair, Number(0.0))),
        )?;
        u.set(
            this,
            "_mapNamesAlways",
            Flag(!u.equals(map_names, Number(0.0))),
        )?;
        u.set(
            this,
            "_minimapNames",
            Flag(!u.equals(minimap_names, Number(0.0))),
        )?;
        u.send(this, "showMapNames", &[])?;
        Ok(Undefined)
    }

    fn srp_perf_readout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.set(
            u.get(this, "_perfReadout")?,
            "x",
            u.path(this, &["gameInfo", "x"])?,
        )?;
        u.set(
            u.get(this, "_perfReadout")?,
            "y",
            u.plus(
                u.get(
                    u.send(
                        u.get(this, "gameInfo")?,
                        "getBounds",
                        &[u.get(this, "_stageLayer")?],
                    )?,
                    "bottom",
                )?,
                Number(4.0),
            ),
        )?;
        u.send(u.get(this, "_perfReadout")?, "update", &[values])?;
        Ok(Undefined)
    }

    fn show_scores(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.path(this, &["player_list", "players"])?, "namesOnly", {
            let test = u.get(this, "_scoresHidden")?;
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!u.get(this, "_forcedView")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.path(this, &["_forcedView", "forced"])?
                    }
                }
            }
        })?;
        Ok(Undefined)
    }

    fn show_oxygen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "oxygen_count")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn set_oxygen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let percent = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let time = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(u.get(this, "oxygen_count")?, "set_oxygen", &[percent, time])?;
        Ok(Undefined)
    }

    fn set_teams_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team1 = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            u.path(this, &["player_list", "players", "team1"])?,
            "text",
            team1,
        )?;
        u.set(
            u.path(this, &["player_list", "players", "team2"])?,
            "text",
            team1,
        )?;
        Ok(Undefined)
    }

    fn list_set_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_players = Value::arg(args, 0);
        u.send(
            u.path(this, &["player_list", "players"])?,
            "addPlayersList",
            &[v_players],
        )?;
        u.send(u.get(this, "tabMinimap")?, "setPlayerNames", &[v_players])?;
        u.send(u.get(this, "minimap")?, "setPlayerNames", &[v_players])?;
        Ok(Undefined)
    }

    fn show_map_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let alt_held = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_mapNamesAlt", alt_held)?;
        u.send(this, "showMapNames", &[])?;
        Ok(Undefined)
    }

    fn show_map_names_2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["player_list", "minimap"])?,
            "namesShown",
            Flag(!u.equals(
                u.get(this, "_mapNamesAlt")?,
                u.get(this, "_mapNamesAlways")?,
            )),
        )?;
        u.set(
            u.get(this, "minimap")?,
            "namesShown",
            u.get(this, "_minimapNames")?,
        )?;
        Ok(Undefined)
    }

    fn list_update_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_player = Value::arg(args, 0);
        u.send(
            u.path(this, &["player_list", "players"])?,
            "updatePlayer",
            &[v_player],
        )?;
        Ok(Undefined)
    }

    fn show_player_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(bool)) {
            u.send(u.get(this, "_rowMenu")?, "close", &[])?;
        }
        u.set(u.get(this, "player_list")?, "visible", bool)?;
        u.set(u.get(this, "tabMinimap")?, "held", Flag(!(u.truth(bool))))?;
        u.set(u.get(this, "_forcedView")?, "tab", bool)?;
        u.set(u.get(this, "questTaskList")?, "visible", {
            let test = {
                let test = bool;
                if !u.truth(test) {
                    test
                } else {
                    u.path(this, &["questList", "visible"])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.path(this, &["_forcedView", "forced"])?)))
            }
        })?;
        Ok(Undefined)
    }

    fn srp_player_menu(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let add_friend = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let mute = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let muted = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        u.send(
            u.get(this, "_rowMenu")?,
            "offered",
            &[
                place,
                Flag(!u.equals(add_friend, Number(0.0))),
                Flag(!u.equals(mute, Number(0.0))),
                muted,
            ],
        )?;
        Ok(Undefined)
    }

    fn srp_friend_request(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let sent = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "_rowMenu")?,
            "requested",
            &[place, Flag(!u.equals(sent, Number(0.0)))],
        )?;
        Ok(Undefined)
    }

    fn srp_chat_mute(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let sent = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "_rowMenu")?,
            "muted",
            &[place, Flag(!u.equals(sent, Number(0.0)))],
        )?;
        Ok(Undefined)
    }

    fn show_debug_damage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(bool)) {
            if u.truth(u.send(this, "contains", &[u.get(this, "damageDebug")?])?) {
                u.send(this, "removeChild", &[u.get(this, "damageDebug")?])?;
            }
        } else if !(u.truth(u.send(this, "contains", &[u.get(this, "damageDebug")?])?)) {
            u.send(this, "addChild", &[u.get(this, "damageDebug")?])?;
            u.set(u.get(this, "damageDebug")?, "visible", Flag(true))?;
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        } else if !(u.truth(u.path(this, &["damageDebug", "visible"])?)) {
            u.set(u.get(this, "damageDebug")?, "visible", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn show_premium_players(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn show_pregame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "pregameInfo")?, "visible", bool)?;
        u.send(
            u.get(this, "_modeNotice")?,
            "update",
            &[u.builtin(Builtin::Time, &[])?, Flag(true), bool],
        )?;
        u.send(this, "followModeNotice", &[])?;
        u.send(this, "placeResearchCountdowns", &[])?;
        Ok(Undefined)
    }

    fn set_pregame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = u.coerce(Value::arg(args, 0), Kind::String);

        u.set(this, "_pregameText", value)?;
        let side = u.coerce(
            if (u.truth(u.get(this, "minimap")?))
                && (u.truth(u.path(this, &["minimap", "factionWars"])?))
            {
                u.path(this, &["_profilePanel", "profileSelector", "faction"])?
            } else {
                Null
            },
            Kind::String,
        );
        if (u.truth(side)) && (u.truth(value)) {
            u.set(
                u.path(this, &["pregameInfo", "contextText"])?,
                "multiline",
                Flag(true),
            )?;
            value = u.coerce(u.add(&[side, u.text("\x0a"), value]), Kind::String);
        }
        u.send(
            u.class("survarium.modes.ModeIntroText")?,
            "pregame",
            &[u.path(this, &["pregameInfo", "contextText"])?, Null, value],
        )?;
        if u.compare(
            u.path(this, &["pregameInfo", "contextText", "width"])?,
            Number(400.0),
            Comparison::Greater,
        ) {
            u.set(
                u.path(this, &["pregameInfo", "contextText"])?,
                "x",
                Number(0.0),
            )?;
        } else {
            u.set(
                u.path(this, &["pregameInfo", "contextText"])?,
                "x",
                Number(
                    ((400.0)
                        - (u.number(u.path(this, &["pregameInfo", "contextText", "textWidth"])?)))
                        / (2.0),
                ),
            )?;
        }
        u.send(this, "placeResearchCountdowns", &[])?;
        Ok(Undefined)
    }

    fn show_game_info(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "progress_indicator")?, "visible", bool)?;
        Ok(Undefined)
    }

    fn show_crosshair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(u.get(this, "crosshair")?) {
            u.send(u.get(this, "crosshair")?, "setCrosshairVisible", &[bool])?;
        }
        u.send(u.get(this, "stage")?, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn show_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(bool) {
            if u.truth(u.get(this, "ammoInd")?) {
                u.set(u.get(this, "ammoInd")?, "visible", Flag(true))?;
            }
        } else if u.truth(u.get(this, "ammoInd")?) {
            u.set(u.get(this, "ammoInd")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn show_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(bool) {
            if u.truth(u.get(this, "quick_slots")?) {
                u.set(u.get(this, "quick_slots")?, "visible", Flag(true))?;
            }
        } else if u.truth(u.get(this, "quick_slots")?) {
            u.set(u.get(this, "quick_slots")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn set_weapon_fire_queue_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "ammoInd")?, "setQueueSize", &[size])?;
        Ok(Undefined)
    }

    fn set_weapon_ammo_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "ammoInd")?, "setAmmoClip", &[size])?;
        Ok(Undefined)
    }

    fn set_weapon_ammo_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ammo_type = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "ammoInd")?, "setActiveAmmo", &[ammo_type])?;
        Ok(Undefined)
    }

    fn set_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "ammoInd")?, "setAmmo", &[value])?;
        Ok(Undefined)
    }

    fn set_body_part_hp(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(u.number(Value::arg(args, 1)));
        let break_point = Number(u.number(Value::arg(args, 2)));
        u.send(
            u.get(this, "damageInd")?,
            "partHP",
            &[part, value, break_point],
        )?;
        Ok(Undefined)
    }

    fn crit_player_body_part(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2.0))) as u32,
        ));
        u.send(u.get(this, "damageInd")?, "crit", &[part, value])?;
        Ok(Undefined)
    }

    fn set_body_part_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2.0))) as u32,
        ));
        u.send(u.get(this, "damageInd")?, "crit", &[part, value])?;
        Ok(Undefined)
    }

    fn heal_player_body_part(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "damageInd")?, "heal", &[part])?;
        Ok(Undefined)
    }

    fn reset_damage_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "removeChild", &[u.get(this, "damageInd")?])?;
        u.send(u.get(this, "damageInd")?, "stop", &[])?;
        u.send(u.get(this, "damageInd")?, "reset", &[])?;
        u.set(
            this,
            "damageInd",
            u.construct(u.class("SrvDamageIndicator")?, &[])?,
        )?;
        u.send(
            u.get(this, "damageInd")?,
            "setHitmarkContainer",
            &[u.get(this, "hitmarkContainer")?],
        )?;
        u.send(
            u.get(this, "damageInd")?,
            "setCriticalIndicator",
            &[u.get(this, "critInd")?],
        )?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "damageInd")?,
                u.send(this, "getChildIndex", &[u.get(this, "hud_overlay")?])?,
            ],
        )?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleX",
            Number((u.number(u.get(this, "stageWidth")?)) / (1280.0)),
        )?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleY",
            Number((u.number(u.get(this, "stageHeight")?)) / (720.0)),
        )?;
        u.send(u.get(this, "damageInd")?, "setHP", &[Number(100.0)])?;
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_artefactOfferKey", u.text(""))?;
        u.set(this, "_artefactOfferValue", u.text(""))?;
        u.set(
            this,
            "_nativeContext",
            u.record(&[
                ("text", u.text("")),
                ("value", Number(0.0)),
                ("visible", Flag(true)),
            ]),
        )?;
        u.send(u.get(this, "_modeNotice")?, "reset", &[])?;
        u.send(this, "followModeNotice", &[])?;
        u.set(this, "_pregameText", u.text(""))?;
        u.send(u.get(this, "_roomHistory")?, "reset", &[])?;
        u.send(this, "followRoomHistory", &[])?;
        u.send(this, "hide_interface", &[Flag(false)])?;
        u.send(this, "clear_minimap", &[])?;
        u.send(u.get(this, "chat")?, "clear", &[])?;
        u.send(u.get(this, "voiceSpeakers")?, "clear", &[])?;
        u.send(this, "show_ammo", &[Flag(false)])?;
        u.send(this, "show_slots", &[Flag(false)])?;
        u.send(this, "show_game_info", &[Flag(false)])?;
        u.send(this, "show_crosshair", &[Flag(false)])?;
        u.send(this, "show_player_list", &[Flag(false)])?;
        u.send(this, "show_profiles_selector", &[Flag(false)])?;
        u.send(this, "show_oxygen", &[Flag(false)])?;
        u.send(this, "show_stamina", &[Flag(false)])?;
        u.send(u.get(this, "combatLog")?, "clear", &[])?;
        u.send(
            u.get(this, "crosshair")?,
            "setDamage",
            &[Number(0.0), Number(0.0), Flag(false), Flag(false)],
        )?;
        u.send(u.get(this, "damageInd")?, "reset", &[])?;
        u.send(
            u.get(this, "damageInd")?,
            "setHitmarkContainer",
            &[u.cast(u.get(this, "hitmarkContainer")?, u.class("Sprite")?)],
        )?;
        u.send(u.get(this, "quick_slots")?, "clean", &[])?;
        u.send(this, "srp_hold_charge", &[Number(6.0), Number(0.0)])?;
        u.set(u.get(this, "contextInfo")?, "visible", Flag(true))?;
        u.set(u.get(this, "contextInfo2")?, "visible", Flag(false))?;
        u.set(u.get(this, "connectionInfo")?, "visible", Flag(false))?;
        u.send(this, "show_pregame", &[Flag(false)])?;
        u.send(this, "set_match_time", &[u.text("")])?;
        u.send(u.get(this, "deathEyes")?, "countdown", &[u.text("")])?;
        u.set(u.get(this, "deathEyes")?, "black", Flag(false))?;
        u.send(this, "endArtefactHunt", &[])?;
        u.send(
            this,
            "showFrozen",
            &[u.get(u.class("survarium.modes.FrozenPlaces")?, "NONE")?],
        )?;
        u.send(
            this,
            "showRevealed",
            &[u.get(u.class("survarium.modes.RevealedPlaces")?, "NONE")?],
        )?;
        u.send(this, "resetRevealNotice", &[])?;
        if u.truth(u.path(this, &["progress_indicator", "respawn_time"])?) {
            u.send(this, "set_respawn_time", &[u.text("")])?;
        }
        Ok(Undefined)
    }

    fn srp_voice_talking(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let speakers = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "voiceSpeakers")?, "update", &[speakers])?;
        Ok(Undefined)
    }

    fn srp_voice_menu(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offered = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let muted = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        u.send(
            u.get(this, "_rowMenu")?,
            "voiceOffered",
            &[
                place,
                Flag(!u.equals(offered, Number(0.0))),
                Flag(!u.equals(muted, Number(0.0))),
            ],
        )?;
        Ok(Undefined)
    }

    fn srp_voice_mute(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let done = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.get(this, "_rowMenu")?,
            "voiceMuted",
            &[place, Flag(!u.equals(done, Number(0.0)))],
        )?;
        Ok(Undefined)
    }

    fn clear_minimap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "minimap")?, "clear_minimap", &[])?;
        u.send(u.get(this, "tabMinimap")?, "clear_minimap", &[])?;
        Ok(Undefined)
    }

    fn set_minimap_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "minimap")?, "setProps", &[value])?;
        u.send(u.get(this, "tabMinimap")?, "setProps", &[value])?;
        u.send(this, "updateFullMinimapLayout", &[])?;
        Ok(Undefined)
    }

    fn update_full_minimap_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let st_x = Number(f64::from(u.int(Number(440.0)) as u32));
        let st_y = Number(f64::from(u.int(Number(245.0)) as u32));
        let area = Number(f64::from(u.int(Number(460.0)) as u32));
        let rect = u.send(u.get(this, "tabMinimap")?, "getVisibleRectangle", &[])?;
        let map_size_x = Number(f64::from(u.int(u.get(rect, "width")?)));
        let map_size_y = Number(f64::from(u.int(u.get(rect, "height")?)));
        u.set(
            u.get(this, "tabMinimap")?,
            "x",
            u.plus(
                Number((u.number(st_x)) - (u.number(u.get(rect, "x")?))),
                Number(((u.number(area)) - (u.number(map_size_x))) / (2.0)),
            ),
        )?;
        u.set(
            u.get(this, "tabMinimap")?,
            "y",
            u.plus(
                Number((u.number(st_y)) - (u.number(u.get(rect, "y")?))),
                Number(((u.number(area)) - (u.number(map_size_y))) / (2.0)),
            ),
        )?;
        Ok(Undefined)
    }

    fn update_objects(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let objects_array = Value::arg(args, 0);
        u.send(u.get(this, "minimap")?, "setObjectData", &[objects_array])?;
        u.send(
            u.get(this, "tabMinimap")?,
            "setObjectData",
            &[objects_array],
        )?;
        Ok(Undefined)
    }

    fn update_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players_array = Value::arg(args, 0);
        u.send(u.get(this, "minimap")?, "setPlayersData", &[players_array])?;
        u.send(
            u.get(this, "tabMinimap")?,
            "setPlayersData",
            &[players_array],
        )?;
        Ok(Undefined)
    }

    fn update_local_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let position_x = Number(u.number(Value::arg(args, 0)));
        let position_y = Number(u.number(Value::arg(args, 1)));
        let rotation = Number(u.number(Value::arg(args, 2)));
        let team = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        u.send(
            u.get(this, "minimap")?,
            "updatePlayerPos",
            &[position_x, position_y, rotation, team],
        )?;
        u.send(
            u.get(this, "tabMinimap")?,
            "updatePlayerPos",
            &[position_x, position_y, rotation, team],
        )?;
        if (u.compare(
            Number((u.number(u.get(this, "_last_rotation")?)) - (u.number(rotation))),
            Number(0.0001),
            Comparison::Greater,
        )) || (u.compare(
            Number((u.number(u.get(this, "_last_rotation")?)) - (u.number(rotation))),
            Number(-0.0001),
            Comparison::Less,
        )) {
            u.set(this, "_last_rotation", rotation)?;
            u.send(u.get(this, "damageInd")?, "updateHitmarks", &[rotation])?;
        }
        Ok(Undefined)
    }

    fn set_rotable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rotable = Flag(u.truth(Value::arg(args, 0)));
        u.send(u.get(this, "minimap")?, "setRotable", &[rotable])?;
        Ok(Undefined)
    }

    fn set_game_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut other: Value;

        if ((!u.send(this, "topRow", &[])?.missing())
            || (u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_ARMS_RACE")?,
            )))
            && (u.truth(u.path(this, &["progress_indicator", "layoutData"])?))
        {
            u.set(
                u.path(this, &["progress_indicator", "layoutData"])?,
                "alignH",
                u.text("center"),
            )?;
        }
        if !u.get(this, "_researchCountdowns")?.missing() {
            u.send(u.get(this, "_researchCountdowns")?, "restore", &[])?;
            u.set(this, "_researchCountdowns", Null)?;
        }
        u.set(this, "_gameType", type_)?;
        u.set(this, "_freezeContext", Null)?;
        u.set(this, "_freezeWasFrozen", Flag(false))?;
        u.send(u.get(this, "roundFade")?, "show", &[Number(0.0)])?;
        if !u.equals(type_, Number(12.0)) {
            u.send(
                this,
                "showFrozen",
                &[u.get(u.class("survarium.modes.FrozenPlaces")?, "NONE")?],
            )?;
            u.send(
                this,
                "showRevealed",
                &[u.get(u.class("survarium.modes.RevealedPlaces")?, "NONE")?],
            )?;
            u.send(this, "resetRevealNotice", &[])?;
        }
        let notice = u.coerce(
            u.send(
                u.class("survarium.modes.ModeIntroText")?,
                "ofGameType",
                &[type_],
            )?,
            Kind::String,
        );
        {
            let iteration_values = u.send(
                u.class("survarium.modes.ModeIntroText")?,
                "gameTypeNotices",
                &[],
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                other = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !u.equals(other, notice) {
                    u.send(u.get(this, "_modeNotice")?, "cancel", &[other])?;
                }
            }
        }
        if !notice.missing() {
            u.send(u.get(this, "_modeNotice")?, "begin", &[notice])?;
        }
        u.send(this, "refresh_context", &[])?;
        u.set(
            u.get(this, "researchUnits")?,
            "visible",
            Flag(u.equals(type_, u.get(this, "GAME_MODE_RESEARCH")?)),
        )?;
        u.send(
            u.get(this, "researchUnits")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onResearchFrame")?,
            ],
        )?;
        if !u.equals(type_, u.get(this, "GAME_MODE_ARTEFACT_HUNT")?) {
            u.send(this, "endArtefactHunt", &[])?;
        }
        if !u.equals(type_, u.get(this, "GAME_MODE_CATCH_BATTERY")?) {
            u.send(this, "endCatchBattery", &[])?;
        }
        if !u.equals(type_, u.get(this, "GAME_MODE_ARMS_RACE")?) {
            u.send(this, "endArmsRace", &[])?;
        }
        let solo = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(type_, u.get(this, "GAME_MODE_FREE_FOR_ALL")?));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(type_, u.get(this, "GAME_MODE_CATCH_BATTERY")?))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(type_, u.get(this, "GAME_MODE_ARMS_RACE")?))
            }
        }));
        u.set(u.path(this, &["player_list", "players"])?, "ranked", solo)?;
        u.set(u.get(this, "chat")?, "teamChannel", Flag(!(u.truth(solo))))?;
        u.send(u.get(this, "_ffaProgress")?, "hide", &[])?;
        if u.equals(type_, u.get(this, "GAME_MODE_CATCH_BATTERY")?) {
            u.send(
                u.get(this, "progress_indicator")?,
                "gotoAndStop",
                &[u.plus(u.get(this, "GAME_MODE_TEAMDEATHMATCH")?, Number(1.0))],
            )?;
            u.send(
                u.get(this, "_ffaProgress")?,
                "show",
                &[u.get(this, "progress_indicator")?],
            )?;
            u.set(
                u.get(this, "minimap")?,
                "catchBattery",
                u.set(u.get(this, "tabMinimap")?, "catchBattery", Flag(true))?,
            )?;
            u.send(this, "followTopRow", &[])?;
            u.send(this, "drawCatchBattery", &[])?;
            return Ok(Undefined);
        }
        if (u.equals(type_, u.get(this, "GAME_MODE_FREE_FOR_ALL")?))
            || (u.equals(type_, u.get(this, "GAME_MODE_ARMS_RACE")?))
        {
            u.send(
                u.get(this, "progress_indicator")?,
                "gotoAndStop",
                &[u.plus(u.get(this, "GAME_MODE_TEAMDEATHMATCH")?, Number(1.0))],
            )?;
            u.send(
                u.get(this, "_ffaProgress")?,
                "show",
                &[u.get(this, "progress_indicator")?],
            )?;
            if u.equals(type_, u.get(this, "GAME_MODE_ARMS_RACE")?) {
                u.send(this, "followTopRow", &[])?;
                u.send(this, "followIndicator", &[])?;
            }
            return Ok(Undefined);
        }
        if u.equals(type_, Number(12.0)) {
            u.send(
                u.get(this, "progress_indicator")?,
                "gotoAndStop",
                &[u.plus(u.get(this, "GAME_MODE_TEAMDEATHMATCH")?, Number(1.0))],
            )?;
            u.send(this, "set_game_progress", &[Number(0.0), Number(0.0)])?;
            return Ok(Undefined);
        }
        if !u.send(this, "topRow", &[])?.missing() {
            u.send(this, "followTopRow", &[])?;
            u.send(
                u.get(this, "progress_indicator")?,
                "gotoAndStop",
                &[u.plus(u.get(this, "GAME_MODE_TEAMDEATHMATCH")?, Number(1.0))],
            )?;
            if u.truth(u.path(this, &["progress_indicator", "team1LastPlayers"])?) {
                u.set(
                    u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                    "visible",
                    Flag(false),
                )?;
                u.set(
                    u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                    "visible",
                    Flag(false),
                )?;
            }
            u.send(this, "drawArtefactHunt", &[])?;
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "progress_indicator")?,
            "gotoAndStop",
            &[u.plus(u.get(this, "_gameType")?, Number(1.0))],
        )?;
        Ok(Undefined)
    }

    fn freeze_tag_score(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let own = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let other = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let wins = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        if !u.equals(u.get(this, "_gameType")?, Number(12.0)) {
            u.send(this, "set_game_type", &[Number(12.0)])?;
        }
        u.set(
            u.path(this, &["progress_indicator", "team_1_score"])?,
            "maximum",
            wins,
        )?;
        u.set(
            u.path(this, &["progress_indicator", "team_2_score"])?,
            "maximum",
            wins,
        )?;
        u.send(this, "set_game_progress", &[own, other])?;
        Ok(Undefined)
    }

    fn freeze_tag_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let frozen = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let progress = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let status = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let remaining = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        let thaw = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        let thaws_in = Number(f64::from(u.int(Value::arg(args, 5)) as u32));
        let whole = Number(f64::from(
            u.int(args.get(6).copied().unwrap_or(Number(0.0))) as u32,
        ));

        u.send(
            u.get(this, "roundFade")?,
            "show",
            &[u.send(
                u.class("survarium.modes.RoundFade")?,
                "blackOf",
                &[
                    status,
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            Number((u.number(whole)) - (u.number(remaining))),
                        ],
                    )?,
                    whole,
                ],
            )?],
        )?;
        let is_frozen = Flag(!u.equals(frozen, Number(0.0)));
        if (u.truth(is_frozen)) && (!(u.truth(u.get(this, "_freezeWasFrozen")?))) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(12.0)],
            )?;
        }
        u.set(this, "_freezeWasFrozen", is_frozen)?;
        u.send(this, "showFreezeResult", &[status, remaining])?;
        let text: Value = if (u.compare(status, Number(1.0), Comparison::GreaterEqual))
            && (u.compare(status, Number(6.0), Comparison::LessEqual))
        {
            u.set(this, "_freezeContext", Null)?;
            u.send(this, "refresh_context", &[])?;
            return Ok(Undefined);
        } else if u.equals(status, Number(8.0)) {
            u.coerce(
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_final_countdown")],
                    )?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.modes.ArtefactHuntLook")?,
                        "clock",
                        &[remaining],
                    )?,
                ]),
                Kind::String,
            )
        } else if u.truth(is_frozen) {
            u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.text("st_srp_hud_freeze_frozen"),
                        u.send(u.class("HUD")?, "freezeClock", &[thaws_in])?,
                    ],
                )?,
                Kind::String,
            )
        } else {
            u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.compare(progress, Number(0.0), Comparison::Greater) {
                        u.text("st_srp_hud_freeze_thawing")
                    } else {
                        u.text("st_srp_hud_freeze_help")
                    }],
                )?,
                Kind::String,
            )
        };
        u.set(
            this,
            "_freezeContext",
            if (!u.equals(status, Number(7.0)))
                && (((u.truth(is_frozen))
                    || (u.compare(progress, Number(0.0), Comparison::Greater)))
                    || (!u.equals(status, Number(0.0))))
            {
                u.record(&[
                    ("text", text),
                    (
                        "value",
                        if u.equals(status, Number(0.0)) {
                            u.send(
                                u.class("Math")?,
                                "floor",
                                &[Number(((u.number(progress)) * (100.0)) / (u.number(thaw)))],
                            )?
                        } else {
                            Number(0.0)
                        },
                    ),
                    ("visible", Flag(true)),
                ])
            } else {
                Null
            },
        )?;
        u.send(this, "refresh_context", &[])?;
        Ok(Undefined)
    }

    fn show_freeze_result(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let status = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let remaining = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut text = Null;
        if (u.compare(status, Number(1.0), Comparison::GreaterEqual))
            && (u.compare(status, Number(3.0), Comparison::LessEqual))
        {
            text = u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.equals(status, Number(1.0)) {
                        u.text("st_srp_hud_freeze_win")
                    } else {
                        if u.equals(status, Number(2.0)) {
                            u.text("st_srp_hud_freeze_lose")
                        } else {
                            u.text("st_srp_hud_freeze_draw")
                        }
                    }],
                )?,
                Kind::String,
            );
        } else if (u.compare(status, Number(4.0), Comparison::GreaterEqual))
            && (u.compare(status, Number(6.0), Comparison::LessEqual))
        {
            text = u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        if u.equals(status, Number(4.0)) {
                            u.text("st_srp_hud_freeze_round_win")
                        } else {
                            if u.equals(status, Number(5.0)) {
                                u.text("st_srp_hud_freeze_round_lose")
                            } else {
                                u.text("st_srp_hud_freeze_round_draw")
                            }
                        },
                        u.string(u.send(
                            u.class("Math")?,
                            "ceil",
                            &[Number((u.number(remaining)) / (1000.0))],
                        )?),
                    ],
                )?,
                Kind::String,
            );
        }
        if (!text.missing()) && (!u.equals(text, u.path(this, &["_freezeNotice", "text"])?)) {
            u.send(
                this,
                "showShortMessage",
                &[
                    u.get(this, "_freezeNotice")?,
                    text,
                    u.get(u.class("HUD")?, "NOTICE_SIZE")?,
                    u.get(u.class("Number")?, "POSITIVE_INFINITY")?,
                ],
            )?;
        } else if ((text.missing()) && (!u.get(this, "_freezeResult")?.missing()))
            && (u.equals(
                u.path(this, &["_freezeNotice", "text"])?,
                u.get(this, "_freezeResult")?,
            ))
        {
            u.send(
                u.get(this, "_freezeNotice")?,
                "fadeOut",
                &[u.builtin(Builtin::Time, &[])?],
            )?;
        }
        u.set(this, "_freezeResult", text)?;
        Ok(Undefined)
    }

    fn freeze_clock(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let ms = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let seconds = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number((u.number(ms)) / (1000.0))],
        )?) as u32));
        let rest = Number(f64::from(u.int(Number((u.number(seconds)) % (60.0))) as u32));
        Ok(u.coerce(
            u.add(&[
                u.string(u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number((u.number(seconds)) / (60.0))],
                )?),
                u.text(":"),
                if u.compare(rest, Number(10.0), Comparison::Less) {
                    u.text("0")
                } else {
                    u.text("")
                },
                u.string(rest),
            ]),
            Kind::String,
        ))
    }

    fn freeze_tag_rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if !u.equals(mask, u.path(this, &["_frozen", "mask"])?) {
            u.send(
                this,
                "showFrozen",
                &[u.construct(u.class("survarium.modes.FrozenPlaces")?, &[mask])?],
            )?;
        }
        Ok(Undefined)
    }

    fn show_frozen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = Value::arg(args, 0);
        u.set(this, "_frozen", places)?;
        u.set(u.path(this, &["player_list", "players"])?, "frozen", places)?;
        u.set(u.get(this, "minimap")?, "frozen", places)?;
        u.set(u.get(this, "tabMinimap")?, "frozen", places)?;
        Ok(Undefined)
    }

    fn freeze_tag_revealed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if !u.equals(mask, u.path(this, &["_revealed", "mask"])?) {
            u.send(
                this,
                "showRevealed",
                &[u.construct(u.class("survarium.modes.RevealedPlaces")?, &[mask])?],
            )?;
        }
        Ok(Undefined)
    }

    fn freeze_tag_reveal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let own = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let own_left = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let enemy = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let enemy_left = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        u.send(
            u.get(this, "_revealNotice")?,
            "tell",
            &[own, own_left, enemy, enemy_left],
        )?;
        if !u.path(this, &["_revealNotice", "text"])?.missing() {
            u.send(
                this,
                "showShortMessage",
                &[
                    u.get(this, "_freezeNotice")?,
                    u.path(this, &["_revealNotice", "text"])?,
                    u.get(u.class("HUD")?, "NOTICE_SIZE")?,
                    u.get(u.class("HUD")?, "REVEAL_POPUP_MS")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn reset_reveal_notice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "_revealNotice")?, "reset", &[])?;
        u.send(u.get(this, "_freezeNotice")?, "hide", &[])?;
        u.set(this, "_freezeResult", Null)?;
        Ok(Undefined)
    }

    fn get_freeze_notice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_freezeNotice")
    }

    fn show_short_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message = Value::arg(args, 0);
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        let size = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let hold_ms = Number(u.number(Value::arg(args, 3)));
        u.send(
            message,
            "show",
            &[text, size, hold_ms, u.builtin(Builtin::Time, &[])?],
        )?;
        u.send(this, "addChild", &[u.get(message, "clip")?])?;
        u.send(this, "placeShortMessages", &[])?;
        u.send(this, "followShortMessages", &[])?;
        Ok(Undefined)
    }

    fn place_short_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let shared = u.path(this, &["contextInfo3", "mc_text", "contextText"])?;
        let own = u.path(this, &["_freezeNotice", "clip", "mc_text", "contextText"])?;
        let shared_data = u.path(this, &["contextInfo3", "layoutData"])?;
        let own_data = u.path(this, &["_freezeNotice", "clip", "layoutData"])?;
        if (shared_data.missing()) || (own_data.missing()) {
            return Ok(Undefined);
        }
        u.set(
            shared_data,
            "offsetV",
            Number(
                (((u.number(u.get(this, "stageHeight")?)) / (100.0))
                    * (u.number(u.get(this, "_messageShift")?)))
                    - ((u.number(u.get(shared, "textHeight")?))
                        / (u.number(u.get(shared, "numLines")?))),
            ),
        )?;
        u.set(
            own_data,
            "offsetV",
            Number(
                (((u.number(u.get(this, "stageHeight")?)) / (100.0))
                    * (u.number(u.get(u.class("HUD")?, "NOTICE_SHIFT")?)))
                    - ((u.number(u.get(own, "textHeight")?)) / (u.number(u.get(own, "numLines")?))),
            ),
        )?;
        if u.truth(u.get(this, "layout")?) {
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        }
        u.set(
            this,
            "_messagesFloor",
            u.send(this, "modeNoticeFloor", &[])?,
        )?;
        let shared_bounds = u.send(shared, "getBounds", &[this])?;
        let down = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(this, "_messagesFloor")?))
                        - (u.number(u.get(shared_bounds, "top")?)),
                ),
            ],
        )?));
        {
            let target_obj = shared_data;
            u.set(
                target_obj,
                "offsetV",
                u.plus(u.get(target_obj, "offsetV")?, down),
            )?
        };
        let mut own_floor = Number(u.number(u.get(this, "_messagesFloor")?));
        if (!u.path(this, &["_message", "text"])?.missing())
            && (!u.path(this, &["_freezeNotice", "text"])?.missing())
        {
            own_floor = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    own_floor,
                    u.add(&[
                        u.get(shared_bounds, "bottom")?,
                        down,
                        u.get(u.class("HUD")?, "NOTICE_GAP")?,
                    ]),
                ],
            )?));
        }
        {
            let target_obj = own_data;
            u.set(
                target_obj,
                "offsetV",
                u.plus(
                    u.get(target_obj, "offsetV")?,
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            Number(
                                (u.number(own_floor))
                                    - (u.number(u.get(u.send(own, "getBounds", &[this])?, "top")?)),
                            ),
                        ],
                    )?,
                ),
            )?
        };
        if u.truth(u.get(this, "layout")?) {
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        }
        Ok(Undefined)
    }

    fn mode_notice_floor(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.truth(u.path(this, &["_modeNotice", "visible"])?) {
                u.plus(
                    u.get(
                        u.send(
                            u.path(this, &["_modeNotice", "label"])?,
                            "getBounds",
                            &[this],
                        )?,
                        "bottom",
                    )?,
                    u.get(u.class("HUD")?, "NOTICE_GAP")?,
                )
            } else {
                u.get(u.class("Number")?, "NEGATIVE_INFINITY")?
            },
        )))
    }

    fn follow_short_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?)));
        let mut shown = Flag(u.truth(u.send(u.get(this, "_message")?, "draw", &[now])?));
        shown = Flag(u.truth({
            let test = u.send(u.get(this, "_freezeNotice")?, "draw", &[now])?;
            if u.truth(test) { test } else { shown }
        }));
        if u.truth(shown) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "followShortMessages")?,
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "followShortMessages")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn show_revealed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let places = Value::arg(args, 0);
        u.set(this, "_revealed", places)?;
        u.set(u.get(this, "tabMinimap")?, "revealed", places)?;
        u.set(
            u.get(this, "minimap")?,
            "revealed",
            if u.truth(u.get(u.class("HUD")?, "REVEALED_ON_MINIMAP")?) {
                places
            } else {
                u.get(u.class("survarium.modes.RevealedPlaces")?, "NONE")?
            },
        )?;
        Ok(Undefined)
    }

    fn set_ffa_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let own = Number(f64::from(u.int(Value::arg(args, 0))));
        let top = Number(f64::from(u.int(Value::arg(args, 1))));
        let target = Number(f64::from(u.int(Value::arg(args, 2))));
        u.send(u.get(this, "_ffaProgress")?, "tell", &[own, top, target])?;
        Ok(Undefined)
    }

    fn set_match_time_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time_left = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let time_total = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.path(this, &["progress_indicator", "radialTime"])?,
            "setTime",
            &[time_left, time_total],
        )?;
        Ok(Undefined)
    }

    fn set_match_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.send(this, "matchTime", &[])?, "text", time)?;
        u.send(
            u.get(this, "_modeNotice")?,
            "update",
            &[
                u.builtin(Builtin::Time, &[])?,
                Flag(true),
                u.path(this, &["pregameInfo", "visible"])?,
            ],
        )?;
        u.send(this, "followModeNotice", &[])?;
        Ok(Undefined)
    }

    fn match_time(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((((((u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_TEAMDEATHMATCH")?,
        )) || (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_RESEARCH")?,
        ))) || (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_FREE_FOR_ALL")?,
        ))) || (u.equals(u.get(this, "_gameType")?, Number(12.0))))
            || (u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_ARTEFACT_HUNT")?,
            )))
            || (u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_CATCH_BATTERY")?,
            )))
            || (u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_ARMS_RACE")?,
            ))
        {
            return u.get(u.get(this, "progress_indicator")?, "match_time_2_tdm");
        }
        u.get(u.get(this, "progress_indicator")?, "match_time_2")
    }

    fn show_context(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "_nativeContext")?, "visible", bool)?;
        u.send(this, "refresh_context", &[])?;
        Ok(Undefined)
    }

    fn show_context_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "contextInfo2")?, "visible", bool)?;
        Ok(Undefined)
    }

    fn set_parameterized_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut text = u.coerce(Value::arg(args, 0), Kind::String);
        let fon_size = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let shift = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let time = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(2500.0))) as u32,
        ));
        text = u.coerce(
            u.send(
                u.send(text, "split", &[u.text("%s")])?,
                "join",
                &[u.string(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(time)) / (1000.0))],
                )?)],
            )?,
            Kind::String,
        );
        u.set(this, "_messageShift", shift)?;
        u.send(
            this,
            "showShortMessage",
            &[
                u.get(this, "_message")?,
                text,
                fon_size,
                if !u.equals(time, Number(0.0)) {
                    time
                } else {
                    u.get(u.class("Number")?, "POSITIVE_INFINITY")?
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn hide_parameterized(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_message")?,
            "fadeOut",
            &[u.builtin(Builtin::Time, &[])?],
        )?;
        Ok(Undefined)
    }

    fn set_warning_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let time = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2500.0))),
        ));
        if !(u.truth(u.path(this, &["connectionInfo", "visible"])?)) {
            u.set(u.get(this, "connectionInfo")?, "visible", Flag(true))?;
        }
        u.send(this, "addChild", &[u.get(this, "connectionInfo")?])?;
        if u.equals(
            u.path(this, &["connectionInfo", "currentFrame"])?,
            u.path(this, &["connectionInfo", "totalFrames"])?,
        ) {
            u.send(
                u.get(this, "connectionInfo")?,
                "gotoAndPlay",
                &[Number(0.0)],
            )?;
        }
        if !u.equals(
            u.path(
                this,
                &[
                    "connectionInfo",
                    "mc_text",
                    "mc_text_w",
                    "contextText",
                    "text",
                ],
            )?,
            text,
        ) {
            u.send(
                u.get(this, "connectionInfo")?,
                "gotoAndPlay",
                &[Number(0.0)],
            )?;
            u.send(
                u.path(this, &["connectionInfo", "mc_text", "mc_text_w"])?,
                "setText",
                &[text],
            )?;
        }
        if u.truth(u.get(this, "_warningTimeout")?) {
            u.builtin(Builtin::CancelTimeout, &[u.get(this, "_warningTimeout")?])?;
        }
        u.set(
            this,
            "_warningTimeout",
            u.builtin(Builtin::Timeout, &[u.get(this, "hideWarning")?, time])?,
        )?;
        Ok(Undefined)
    }

    fn hide_warning(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "connectionInfo")?,
            "gotoAndPlay",
            &[u.text("hide")],
        )?;
        Ok(Undefined)
    }

    fn set_context_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        if !(u.truth(u.path(this, &["contextInfo2", "visible"])?)) {
            u.set(u.get(this, "contextInfo2")?, "visible", Flag(true))?;
        }
        u.send(this, "addChild", &[u.get(this, "contextInfo2")?])?;
        if u.equals(
            u.path(this, &["contextInfo2", "currentFrame"])?,
            u.path(this, &["contextInfo2", "totalFrames"])?,
        ) {
            u.send(u.get(this, "contextInfo2")?, "gotoAndPlay", &[Number(0.0)])?;
        }
        if !u.equals(
            u.path(this, &["contextInfo2", "mc_text", "contextText", "text"])?,
            text,
        ) {
            u.send(u.get(this, "contextInfo2")?, "gotoAndPlay", &[Number(0.0)])?;
            u.set(
                u.path(this, &["contextInfo2", "mc_text", "contextText"])?,
                "text",
                text,
            )?;
        }
        if u.truth(u.get(this, "_contextTimeout")?) {
            u.builtin(Builtin::CancelTimeout, &[u.get(this, "_contextTimeout")?])?;
        }
        u.set(
            this,
            "_contextTimeout",
            u.builtin(
                Builtin::Timeout,
                &[u.get(this, "hideContext")?, Number(5000.0)],
            )?,
        )?;
        Ok(Undefined)
    }

    fn hide_context(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "contextInfo2")?, "gotoAndPlay", &[Number(15.0)])?;
        Ok(Undefined)
    }

    fn add_points(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let value = Number(f64::from(u.int(Value::arg(args, 1))));

        u.send(this, "show_context", &[Flag(true)])?;
        u.send(u.get(this, "_pointsTimer")?, "reset", &[])?;
        u.send(u.get(this, "_pointsTimer")?, "start", &[])?;
        let text_field = u.path(this, &["contextInfo", "textPoints"])?;
        u.set(text_field, "border", Flag(true))?;
        u.set(text_field, "selectable", Flag(true))?;
        u.send(
            text_field,
            "appendText",
            &[u.add(&[
                if u.equals(u.get(text_field, "text")?, u.text("")) {
                    u.text("")
                } else {
                    u.text("\x0a")
                },
                text,
                if u.compare(value, Number(0.0), Comparison::Greater) {
                    u.text("+")
                } else {
                    u.text("")
                },
                u.string(value),
            ])],
        )?;
        if u.compare(
            u.get(text_field, "numLines")?,
            Number(4.0),
            Comparison::Greater,
        ) {
            u.set(
                text_field,
                "text",
                u.send(
                    u.get(text_field, "text")?,
                    "slice",
                    &[u.send(text_field, "getLineOffset", &[Number(2.0)])?],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn remove_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let start: Value;
        let text_field = u.path(this, &["contextInfo", "textPoints"])?;
        let mut origin_text = u.coerce(u.get(text_field, "text")?, Kind::String);
        if u.compare(
            u.get(text_field, "numLines")?,
            Number(1.0),
            Comparison::Greater,
        ) {
            start = Number(f64::from(u.int(u.send(
                text_field,
                "getLineLength",
                &[Number(1.0)],
            )?)));
            origin_text = u.coerce(u.send(origin_text, "slice", &[start])?, Kind::String);
        } else {
            origin_text = u.text("");
            u.send(u.get(this, "_pointsTimer")?, "reset", &[])?;
            u.send(u.get(this, "_pointsTimer")?, "stop", &[])?;
        }
        u.set(text_field, "text", origin_text)?;
        Ok(Undefined)
    }

    fn set_context(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let value = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));
        u.set(
            this,
            "_nativeContext",
            u.record(&[("text", text), ("value", value), ("visible", Flag(true))]),
        )?;
        if u.truth(u.get(this, "_contextTimeout2")?) {
            u.builtin(Builtin::CancelTimeout, &[u.get(this, "_contextTimeout2")?])?;
        }
        u.send(this, "refresh_context", &[])?;
        Ok(Undefined)
    }

    fn hide_context_2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "show_context", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn set_tickets_required(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_TEAMDEATHMATCH")?,
        )) || (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_RESEARCH")?,
        )) {
            u.set(
                u.path(this, &["progress_indicator", "team_1_score"])?,
                "maximum",
                value,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_2_score"])?,
                "maximum",
                value,
            )?;
        }
        Ok(Undefined)
    }

    fn set_artifacts_required(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_artifacts", value)?;
        u.send(this, "set_artifacts_progress", &[Number(0.0), Number(0.0)])?;
        u.send(this, "set_artifacts_progress", &[Number(1.0), Number(0.0)])?;
        if u.truth(u.path(this, &["progress_indicator", "layoutData"])?) {
            u.set(
                u.path(this, &["progress_indicator", "layoutData"])?,
                "offsetH",
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["progress_indicator", "width"])?)) / (2.0),
                    )],
                )?,
            )?;
        }
        if u.truth(u.get(this, "layout")?) {
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        }
        Ok(Undefined)
    }

    fn set_teams(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value1 = u.coerce(Value::arg(args, 0), Kind::String);
        let value2 = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(
            u.path(this, &["progress_indicator", "team_1"])?,
            "text",
            value1,
        )?;
        u.set(
            u.path(this, &["progress_indicator", "team_2"])?,
            "text",
            value2,
        )?;
        Ok(Undefined)
    }

    fn set_last_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team1_players = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let team1_total_players = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let team2_players = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let team2_total_players = Number(f64::from(u.int(Value::arg(args, 3)) as u32));
        if u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_TEAMDEATHMATCH")?,
        ) {
            u.set(
                u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                "rendererStep",
                Number(20.0),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                "maximum",
                team1_total_players,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                "value",
                team1_players,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                "rendererStep",
                Number(20.0),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                "maximum",
                team2_total_players,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                "value",
                team2_players,
            )?;
        }
        Ok(Undefined)
    }

    fn set_game_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team1 = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let team2 = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if ((u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_RESEARCH")?,
        )) || (u.equals(u.get(this, "_gameType")?, Number(12.0))))
            && (u.truth(u.path(this, &["progress_indicator", "team_1_score"])?))
        {
            u.set(
                u.path(this, &["progress_indicator", "team1Progress"])?,
                "visible",
                u.set(
                    u.path(this, &["progress_indicator", "team_1_score"])?,
                    "visible",
                    Flag(true),
                )?,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2Progress"])?,
                "visible",
                u.set(
                    u.path(this, &["progress_indicator", "team_2_score"])?,
                    "visible",
                    Flag(true),
                )?,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                "visible",
                Flag(false),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                "visible",
                Flag(false),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_1_score"])?,
                "value",
                team1,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_2_score"])?,
                "value",
                team2,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1Progress"])?,
                "text",
                u.string(team1),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2Progress"])?,
                "text",
                u.string(team2),
            )?;
        } else if u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_TEAMDEATHMATCH")?,
        ) {
            u.set(
                u.path(this, &["progress_indicator", "team1Progress"])?,
                "visible",
                u.set(
                    u.path(this, &["progress_indicator", "team_1_score"])?,
                    "visible",
                    Flag(u.compare(team1, Number(0.0), Comparison::Greater)),
                )?,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2Progress"])?,
                "visible",
                u.set(
                    u.path(this, &["progress_indicator", "team_2_score"])?,
                    "visible",
                    Flag(u.compare(team2, Number(0.0), Comparison::Greater)),
                )?,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1LastPlayers"])?,
                "visible",
                Flag(u.equals(team1, Number(0.0))),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2LastPlayers"])?,
                "visible",
                Flag(u.equals(team2, Number(0.0))),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_1_score"])?,
                "value",
                team1,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_2_score"])?,
                "value",
                team2,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team1Progress"])?,
                "text",
                u.string(team1),
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team2Progress"])?,
                "text",
                u.string(team2),
            )?;
        } else if ((u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_FREE_FOR_ALL")?,
        )) || (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_CATCH_BATTERY")?,
        ))) || (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_ARMS_RACE")?,
        )) {
            u.send(u.get(this, "_ffaProgress")?, "draw", &[])?;
        } else if u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_ARTEFACT_HUNT")?,
        ) {
            u.send(this, "drawHuntBars", &[])?;
        } else {
            u.send(this, "set_artifacts_progress", &[Number(0.0), team1])?;
            u.send(this, "set_artifacts_progress", &[Number(1.0), team2])?;
        }
        if u.truth(u.path(this, &["progress_indicator", "layoutData"])?) {
            u.set(
                u.path(this, &["progress_indicator", "layoutData"])?,
                "offsetH",
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["progress_indicator", "width"])?)) / (2.0),
                    )],
                )?,
            )?;
        }
        if u.truth(u.get(this, "layout")?) {
            u.send(u.get(this, "layout")?, "reflow", &[])?;
        }
        Ok(Undefined)
    }

    fn research_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());

        let mut at: Value;
        let own_team = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(0.0))?) as u32))) as u32,
        ));
        let goal = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(3.0))?) as u32))) as u32,
        ));
        let count = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(4.0))?) as u32))) as u32,
        ));
        let units = u.list(&[]);
        let mut i = Number(0.0);

        while (u.compare(i, count, Comparison::Less))
            && (u.compare(
                u.add(&[Number(5.0), Number((9.0) * (u.number(i))), Number(8.0)]),
                u.get(values, "length")?,
                Comparison::Less,
            ))
        {
            u.iteration()?;
            at = Number(f64::from(
                u.int(u.plus(Number(5.0), Number((9.0) * (u.number(i))))) as u32,
            ));
            u.send(
                units,
                "push",
                &[u.record(&[
                    ("cp_id", Number(f64::from(u.int(u.at(values, at)?) as u32))),
                    (
                        "pos_x",
                        Number(u.number(u.at(values, u.plus(at, Number(1.0)))?)),
                    ),
                    (
                        "pos_y",
                        Number(u.number(u.at(values, u.plus(at, Number(2.0)))?)),
                    ),
                    (
                        "owner",
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(3.0)))?) as u32
                        )),
                    ),
                    (
                        "capturing",
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(4.0)))?) as u32
                        )),
                    ),
                    (
                        "progress",
                        Number(u.number(u.at(values, u.plus(at, Number(5.0)))?)),
                    ),
                    (
                        "inside_0",
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(6.0)))?) as u32
                        )),
                    ),
                    (
                        "inside_1",
                        Number(f64::from(
                            u.int(u.at(values, u.plus(at, Number(7.0)))?) as u32
                        )),
                    ),
                    (
                        "local",
                        Flag(!u.equals(
                            Number(f64::from(
                                u.int(u.at(values, u.plus(at, Number(8.0)))?) as u32
                            )),
                            Number(0.0),
                        )),
                    ),
                    (
                        "left",
                        if u.compare(
                            u.add(&[Number(5.0), Number((9.0) * (u.number(count))), i]),
                            u.get(values, "length")?,
                            Comparison::Less,
                        ) {
                            Number(u.number(u.at(
                                values,
                                u.add(&[Number(5.0), Number((9.0) * (u.number(count))), i]),
                            )?))
                        } else {
                            Number(0.0)
                        },
                    ),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if !u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_RESEARCH")?,
        ) {
            u.send(this, "set_game_type", &[u.get(this, "GAME_MODE_RESEARCH")?])?;
        }
        if (u.truth(u.path(this, &["progress_indicator", "team_1_score"])?))
            && (!u.equals(
                u.path(this, &["progress_indicator", "team_1_score", "maximum"])?,
                goal,
            ))
        {
            u.set(
                u.path(this, &["progress_indicator", "team_1_score"])?,
                "maximum",
                goal,
            )?;
            u.set(
                u.path(this, &["progress_indicator", "team_2_score"])?,
                "maximum",
                goal,
            )?;
        }
        u.send(u.get(this, "researchUnits")?, "update", &[units, own_team])?;
        u.send(this, "placeTopRow", &[])?;
        u.send(
            u.get(this, "minimap")?,
            "setResearchUnits",
            &[units, own_team],
        )?;
        u.send(
            u.get(this, "tabMinimap")?,
            "setResearchUnits",
            &[units, own_team],
        )?;
        Ok(Undefined)
    }

    fn artefact_hunt_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());

        let state = u.send(
            u.class("survarium.modes.ArtefactHuntState")?,
            "parse",
            &[values, u.builtin(Builtin::Time, &[])?],
        )?;
        if state.missing() {
            return Ok(Undefined);
        }
        if !u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_ARTEFACT_HUNT")?,
        ) {
            u.send(
                this,
                "set_game_type",
                &[u.get(this, "GAME_MODE_ARTEFACT_HUNT")?],
            )?;
        }
        u.set(this, "_hunt", state)?;
        u.send(this, "drawArtefactHunt", &[])?;
        Ok(Undefined)
    }

    fn catch_battery_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());

        let state = u.send(
            u.class("survarium.modes.CatchBatteryState")?,
            "parse",
            &[values, u.builtin(Builtin::Time, &[])?],
        )?;
        if state.missing() {
            return Ok(Undefined);
        }
        if !u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_CATCH_BATTERY")?,
        ) {
            u.send(
                this,
                "set_game_type",
                &[u.get(this, "GAME_MODE_CATCH_BATTERY")?],
            )?;
        }
        u.set(this, "_catch", state)?;
        u.send(this, "drawCatchBattery", &[])?;
        Ok(Undefined)
    }

    fn catch_battery_held(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());

        let mut seconds: Value;
        let held = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            seconds = Number(u.number(u.at(values, i)?));
            if ((!(u.truth(u.builtin(Builtin::IsFinite, &[seconds])?)))
                || (u.compare(seconds, Number(0.0), Comparison::Less)))
                || (u.compare(seconds, Number(3600.0), Comparison::Greater))
            {
                return Ok(Undefined);
            }
            u.send(held, "push", &[Number(f64::from(u.int(seconds)))])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(u.path(this, &["player_list", "players"])?, "held", held)?;
        Ok(Undefined)
    }

    fn arms_race_kills(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());

        let mut count: Value;
        if !u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_ARMS_RACE")?,
        ) {
            u.send(
                this,
                "set_game_type",
                &[u.get(this, "GAME_MODE_ARMS_RACE")?],
            )?;
        }
        let kills = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            count = Number(u.number(u.at(values, i)?));
            if (((!(u.truth(u.builtin(Builtin::IsFinite, &[count])?)))
                || (u.compare(count, Number(0.0), Comparison::Less)))
                || (u.compare(count, u.get(this, "LADDER_KILLS")?, Comparison::Greater)))
                || (!u.equals(count, Number(f64::from(u.int(count)))))
            {
                return Ok(Undefined);
            }
            u.send(kills, "push", &[Number(f64::from(u.int(count)))])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(u.path(this, &["player_list", "players"])?, "ladder", kills)?;
        Ok(Undefined)
    }

    fn end_arms_race(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u
            .path(this, &["player_list", "players", "ladder"])?
            .missing()
        {
            u.set(u.path(this, &["player_list", "players"])?, "ladder", Null)?;
        }
        Ok(Undefined)
    }

    fn draw_catch_battery(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_CATCH_BATTERY")?,
        ) {
            return Ok(Undefined);
        }
        let state = u.get(this, "_catch")?;
        let batteries = if state.missing() {
            u.list(&[])
        } else {
            u.get(state, "batteries")?
        };
        let carriers = if state.missing() {
            u.list(&[])
        } else {
            u.get(state, "carriers")?
        };
        if state.missing() {
            u.send(u.get(this, "catchRow")?, "clear", &[])?;
        } else {
            u.send(
                u.get(this, "catchRow")?,
                "draw",
                &[state, u.builtin(Builtin::Time, &[])?],
            )?;
        }
        u.send(
            u.get(this, "minimap")?,
            "setCatchBattery",
            &[batteries, carriers],
        )?;
        u.send(
            u.get(this, "tabMinimap")?,
            "setCatchBattery",
            &[batteries, carriers],
        )?;
        u.send(this, "placeTopRow", &[])?;
        Ok(Undefined)
    }

    fn end_catch_battery(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "_catch")?.missing())
            && (!(u.truth(u.path(this, &["minimap", "catchBattery"])?)))
        {
            return Ok(Undefined);
        }
        u.set(this, "_catch", Null)?;
        u.send(u.get(this, "catchRow")?, "clear", &[])?;
        u.set(u.path(this, &["player_list", "players"])?, "held", Null)?;
        u.set(
            u.get(this, "minimap")?,
            "catchBattery",
            u.set(u.get(this, "tabMinimap")?, "catchBattery", Flag(false))?,
        )?;
        u.send(
            u.get(this, "minimap")?,
            "setCatchBattery",
            &[u.list(&[]), u.list(&[])],
        )?;
        u.send(
            u.get(this, "tabMinimap")?,
            "setCatchBattery",
            &[u.list(&[]), u.list(&[])],
        )?;
        Ok(Undefined)
    }

    fn draw_artefact_hunt(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let state = u.get(this, "_hunt")?;
        if (state.missing())
            || (!u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_ARTEFACT_HUNT")?,
            ))
        {
            return Ok(Undefined);
        }
        u.send(this, "drawHuntBars", &[])?;
        u.send(
            this,
            "spreadHuntBars",
            &[if u.truth(u.get(state, "waveComing")?) {
                u.path(this, &["huntRow", "wave", "room"])?
            } else {
                Number(0.0)
            }],
        )?;
        u.send(
            u.get(this, "huntRow")?,
            "draw",
            &[state, u.builtin(Builtin::Time, &[])?],
        )?;
        u.send(
            u.get(this, "roundFade")?,
            "update",
            &[state, u.builtin(Builtin::Time, &[])?],
        )?;
        u.send(u.get(this, "minimap")?, "setArtefactHunt", &[state])?;
        u.send(u.get(this, "tabMinimap")?, "setArtefactHunt", &[state])?;
        u.send(this, "placeTopRow", &[])?;
        Ok(Undefined)
    }

    fn end_artefact_hunt(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_hunt")?.missing() {
            return Ok(Undefined);
        }
        u.set(this, "_hunt", Null)?;
        u.send(this, "spreadHuntBars", &[Number(0.0)])?;
        u.send(u.get(this, "huntRow")?, "clear", &[])?;
        u.send(u.get(this, "roundFade")?, "update", &[Null, Number(0.0)])?;
        u.send(u.get(this, "minimap")?, "setArtefactHunt", &[Null])?;
        u.send(u.get(this, "tabMinimap")?, "setArtefactHunt", &[Null])?;
        Ok(Undefined)
    }

    fn draw_hunt_bars(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let bar = u.get(this, "progress_indicator")?;
        let state = u.get(this, "_hunt")?;
        if (state.missing()) || (!(u.truth(u.get(bar, "team_1_score")?))) {
            return Ok(Undefined);
        }
        let sudden = Flag(u.truth(u.get(state, "suddenDeath")?));
        u.set(
            u.get(bar, "team_1_score")?,
            "maximum",
            u.set(
                u.get(bar, "team_2_score")?,
                "maximum",
                u.get(state, "goal")?,
            )?,
        )?;
        u.set(
            u.get(bar, "team1Progress")?,
            "visible",
            u.set(
                u.get(bar, "team_1_score")?,
                "visible",
                Flag(!(u.truth(sudden))),
            )?,
        )?;
        u.set(
            u.get(bar, "team2Progress")?,
            "visible",
            u.set(
                u.get(bar, "team_2_score")?,
                "visible",
                Flag(!(u.truth(sudden))),
            )?,
        )?;
        u.set(
            u.get(bar, "team1LastPlayers")?,
            "visible",
            u.set(u.get(bar, "team2LastPlayers")?, "visible", sudden)?,
        )?;
        u.set(
            u.get(bar, "team_1_score")?,
            "value",
            u.get(state, "ownScore")?,
        )?;
        u.set(
            u.get(bar, "team_2_score")?,
            "value",
            u.get(state, "enemyScore")?,
        )?;
        u.set(
            u.get(bar, "team1Progress")?,
            "text",
            u.string(u.get(state, "ownScore")?),
        )?;
        u.set(
            u.get(bar, "team2Progress")?,
            "text",
            u.string(u.get(state, "enemyScore")?),
        )?;
        if u.truth(sudden) {
            u.set(
                u.get(bar, "team1LastPlayers")?,
                "rendererStep",
                u.set(
                    u.get(bar, "team2LastPlayers")?,
                    "rendererStep",
                    Number(20.0),
                )?,
            )?;
            u.set(
                u.get(bar, "team1LastPlayers")?,
                "maximum",
                u.get(state, "ownTotal")?,
            )?;
            u.set(
                u.get(bar, "team1LastPlayers")?,
                "value",
                u.get(state, "ownAlive")?,
            )?;
            u.set(
                u.get(bar, "team2LastPlayers")?,
                "maximum",
                u.get(state, "enemyTotal")?,
            )?;
            u.set(
                u.get(bar, "team2LastPlayers")?,
                "value",
                u.get(state, "enemyAlive")?,
            )?;
        }
        Ok(Undefined)
    }

    fn spread_hunt_bars(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Number(u.number(Value::arg(args, 0)));

        let mut p: Value;

        let mut part: Value;
        let bar = u.get(this, "progress_indicator")?;
        if ((bar.missing()) || (u.get(bar, "match_time_2_tdm")?.missing()))
            || (u.get(bar, "team_1_score")?.missing())
        {
            return Ok(Undefined);
        }
        let parts = u.list(&[
            u.list(&[u.get(bar, "team_1_score")?, Number(-1.0)]),
            u.list(&[u.get(bar, "team1Progress")?, Number(-1.0)]),
            u.list(&[u.get(bar, "team1LastPlayers")?, Number(-1.0)]),
            u.list(&[u.get(bar, "team_2_score")?, Number(1.0)]),
            u.list(&[u.get(bar, "team2Progress")?, Number(1.0)]),
            u.list(&[u.get(bar, "team2LastPlayers")?, Number(1.0)]),
            u.list(&[u.get(bar, "match_time_2_tdm")?, Number(0.0)]),
        ]);
        if u.get(this, "_huntBarsAt")?.missing() {
            if u.equals(room, Number(0.0)) {
                return Ok(Undefined);
            }
            u.set(this, "_huntBarsAt", u.list(&[]))?;
            {
                let iteration_values = parts;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    p = u.at(iteration_values, key_of)?;
                    u.send(
                        u.get(this, "_huntBarsAt")?,
                        "push",
                        &[if u.at(p, Number(0.0))?.missing() {
                            Number(0.0)
                        } else {
                            u.get(u.at(p, Number(0.0))?, "x")?
                        }],
                    )?;
                }
            }
        }
        let k = Number(
            (u.number(u.path(this, &["huntRow", "transform", "concatenatedMatrix", "a"])?))
                / (u.number(u.path(bar, &["transform", "concatenatedMatrix", "a"])?)),
        );
        let half = Number(((u.number(room)) * (u.number(k))) / (2.0));
        let mut i = Number(0.0);
        while u.compare(i, u.get(parts, "length")?, Comparison::Less) {
            u.iteration()?;
            part = u.at(u.at(parts, i)?, Number(0.0))?;
            if !part.missing() {
                u.set(
                    part,
                    "x",
                    u.plus(
                        u.at(u.get(this, "_huntBarsAt")?, i)?,
                        if u.equals(u.at(u.at(parts, i)?, Number(1.0))?, Number(0.0)) {
                            Number(-(u.number(half)))
                        } else {
                            Number(
                                (u.number(u.at(u.at(parts, i)?, Number(1.0))?)) * (u.number(half)),
                            )
                        },
                    ),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.equals(room, Number(0.0)) {
            u.set(this, "_huntBarsAt", Null)?;
        }
        Ok(Undefined)
    }

    fn top_row(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_RESEARCH")?,
        ) {
            return u.get(this, "researchUnits");
        }
        if u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_CATCH_BATTERY")?,
        ) {
            return u.get(this, "catchRow");
        }
        Ok(
            if u.equals(
                u.get(this, "_gameType")?,
                u.get(this, "GAME_MODE_ARTEFACT_HUNT")?,
            ) {
                u.get(this, "huntRow")?
            } else {
                Null
            },
        )
    }

    fn follow_top_row(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "researchUnits")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onResearchFrame")?,
            ],
        )?;
        if u.truth(u.path(this, &["progress_indicator", "layoutData"])?) {
            u.set(
                u.path(this, &["progress_indicator", "layoutData"])?,
                "alignH",
                u.text("none"),
            )?;
        }
        Ok(Undefined)
    }

    fn place_top_row(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut part: Value;

        let row = u.send(this, "topRow", &[])?;
        if row.missing() {
            u.send(this, "followIndicator", &[])?;
            return Ok(Undefined);
        }
        let space = u.get(this, "progress_indicator")?;
        let mut bars = Null;
        let parts = u.list(&[
            u.path(this, &["progress_indicator", "team_1_score"])?,
            u.path(this, &["progress_indicator", "team_2_score"])?,
            u.path(this, &["progress_indicator", "match_time_2_tdm"])?,
            u.path(this, &["progress_indicator", "team1LastPlayers"])?,
            u.path(this, &["progress_indicator", "team2LastPlayers"])?,
        ]);
        let mut top = Number(0.0);
        {
            let iteration_values = parts;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                if (!part.missing()) && (u.truth(u.get(part, "visible")?)) {
                    bars = if bars.missing() {
                        u.send(part, "getBounds", &[space])?
                    } else {
                        u.send(bars, "union", &[u.send(part, "getBounds", &[space])?])?
                    };
                }
            }
        }
        if !bars.missing() {
            top = Number(u.number(u.get(bars, "bottom")?));
        }
        u.set(
            this,
            "_researchX",
            if bars.missing() {
                Number(0.0)
            } else {
                u.plus(
                    u.get(bars, "x")?,
                    Number((u.number(u.get(bars, "width")?)) / (2.0)),
                )
            },
        )?;
        u.set(
            this,
            "_researchY",
            u.plus(
                top,
                if u.equals(row, u.get(this, "researchUnits")?) {
                    u.get(u.class("survarium.controls.ResearchUnits")?, "TOP")?
                } else {
                    u.get(u.class("survarium.modes.ArtefactHuntRow")?, "TOP")?
                },
            ),
        )?;
        u.send(this, "followIndicator", &[])?;
        Ok(Undefined)
    }

    fn follow_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let clock: Value;
        let row = u.send(this, "topRow", &[])?;
        if !row.missing() {
            u.send(
                row,
                "followIndicator",
                &[
                    u.get(this, "progress_indicator")?,
                    u.get(this, "_researchX")?,
                    u.get(this, "_researchY")?,
                ],
            )?;
        } else if (u.equals(
            u.get(this, "_gameType")?,
            u.get(this, "GAME_MODE_ARMS_RACE")?,
        )) && (!u.path(this, &["progress_indicator", "stage"])?.missing())
        {
            clock = u.send(
                u.path(this, &["progress_indicator", "match_time_2_tdm"])?,
                "getBounds",
                &[u.get(this, "progress_indicator")?],
            )?;
            u.send(
                u.class("survarium.controls.TopRow")?,
                "centreIndicator",
                &[
                    u.get(this, "progress_indicator")?,
                    u.plus(
                        u.get(clock, "x")?,
                        Number((u.number(u.get(clock, "width")?)) / (2.0)),
                    ),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_research_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_hunt")?.missing() {
            u.send(
                u.get(this, "huntRow")?,
                "tick",
                &[u.builtin(Builtin::Time, &[])?],
            )?;
            u.send(
                u.get(this, "roundFade")?,
                "update",
                &[u.get(this, "_hunt")?, u.builtin(Builtin::Time, &[])?],
            )?;
        }
        if !u.get(this, "_catch")?.missing() {
            u.send(
                u.get(this, "catchRow")?,
                "tick",
                &[u.builtin(Builtin::Time, &[])?],
            )?;
        }
        u.send(this, "followIndicator", &[])?;
        u.send(this, "placeResearchCountdowns", &[])?;
        Ok(Undefined)
    }

    fn place_research_countdowns(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let row = u.send(this, "topRow", &[])?;
        if (((row.missing())
            || (!(u.truth(u.path(this, &["progress_indicator", "respawn_time"])?))))
            || (!(u.truth(u.path(this, &["progress_indicator", "respawn_time", "textField"])?))))
            || (!(u.truth(u.path(this, &["pregameInfo", "layoutData"])?)))
        {
            return Ok(Undefined);
        }
        if u.get(this, "_researchCountdowns")?.missing() {
            u.set(
                this,
                "_researchCountdowns",
                u.construct(
                    u.class("survarium.controls.ResearchCountdownLayout")?,
                    &[
                        u.path(this, &["progress_indicator", "respawn_time"])?,
                        u.get(this, "pregameInfo")?,
                    ],
                )?,
            )?;
        }
        u.send(u.get(this, "_researchCountdowns")?, "place", &[row])?;
        Ok(Undefined)
    }

    fn set_artifacts_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(
            u.path(this, &["progress_indicator", "art_teams"])?,
            "team",
            team,
        )?;
        u.send(
            u.path(this, &["progress_indicator", "art_teams"])?,
            "set_progress",
            &[value, u.get(this, "_artifacts")?],
        )?;
        if u.equals(team, Number(0.0)) {
            u.set(
                u.path(this, &["progress_indicator", "team_1_progress"])?,
                "text",
                u.string(value),
            )?;
        } else {
            u.set(
                u.path(this, &["progress_indicator", "team_2_progress"])?,
                "text",
                u.string(value),
            )?;
        }
        u.set(
            u.path(this, &["progress_indicator", "team_1_progress"])?,
            "visible",
            u.set(
                u.path(this, &["progress_indicator", "team_2_progress"])?,
                "visible",
                Flag(true),
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_dead_black(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let on = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "deathEyes")?, "black", on)?;
        Ok(Undefined)
    }

    fn set_respawn_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "deathEyes")?, "countdown", &[time])?;
        u.set(
            u.path(this, &["progress_indicator", "respawn_time"])?,
            "text",
            time,
        )?;
        u.send(this, "placeResearchCountdowns", &[])?;
        Ok(Undefined)
    }

    fn set_capture_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        let value = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        if u.equals(
            u.path(this, &["progress_indicator", "currentFrame"])?,
            Number(1.0),
        ) {
            if u.equals(team, Number(1.0)) {
                u.set(
                    u.path(this, &["progress_indicator", "team_1_progress"])?,
                    "text",
                    text,
                )?;
                u.set(
                    u.path(this, &["progress_indicator", "capture_progress_bar_team_1"])?,
                    "value",
                    value,
                )?;
            } else {
                u.set(
                    u.path(this, &["progress_indicator", "team_2_progress"])?,
                    "text",
                    text,
                )?;
                u.set(
                    u.path(this, &["progress_indicator", "capture_progress_bar_team_2"])?,
                    "value",
                    value,
                )?;
            }
        } else if u.equals(
            u.path(this, &["progress_indicator", "currentFrame"])?,
            Number(2.0),
        ) {
            u.set(
                u.path(this, &["progress_indicator", "capture_progress_bar"])?,
                "percent",
                value,
            )?;
        } else if u.equals(
            u.path(this, &["progress_indicator", "currentFrame"])?,
            Number(3.0),
        ) {
            if u.equals(team, Number(1.0)) {
                u.set(
                    u.path(this, &["progress_indicator", "capture_progress_bar"])?,
                    "percent",
                    value,
                )?;
                u.set(
                    u.path(this, &["progress_indicator", "team_1_progress"])?,
                    "text",
                    text,
                )?;
            } else {
                u.set(
                    u.path(this, &["progress_indicator", "capture_progress_bar"])?,
                    "percent",
                    Number((100.0) - (u.number(value))),
                )?;
                u.set(
                    u.path(this, &["progress_indicator", "team_2_progress"])?,
                    "text",
                    text,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn on_hit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let angle = Number(u.number(u.get(value, "direction")?));
        let amount = Number(u.number(u.get(value, "amount")?));
        let point = u.construct(
            u.class("Point")?,
            &[
                u.send(u.class("Math")?, "cos", &[angle])?,
                u.send(u.class("Math")?, "sin", &[angle])?,
            ],
        )?;
        u.send(u.get(this, "damageInd")?, "hit", &[point, amount, angle])?;
        Ok(Undefined)
    }

    fn on_hit_v(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x_component = Number(u.number(Value::arg(args, 0)));
        let y_component = Number(u.number(Value::arg(args, 1)));
        let amount = Number(u.number(Value::arg(args, 2)));

        let point = u.construct(u.class("Point")?, &[x_component, y_component])?;
        u.send(u.get(this, "damageInd")?, "hit", &[point, amount])?;
        Ok(Undefined)
    }

    fn show_container_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(u.get(this, "container_icon")?, "visible", Flag(true))?;
        u.send(
            u.get(this, "container_icon")?,
            "gotoAndStop",
            &[u.plus(value, Number(1.0))],
        )?;
        Ok(Undefined)
    }

    fn hide_container_icon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "container_icon")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn show_warning_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["gameInfo", "syncIcon"])?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.send(
            u.path(this, &["gameInfo", "syncIcon", "arrowsContainer"])?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        Ok(Undefined)
    }

    fn set_crosshair_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let y = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(
            u.get(this, "crosshair")?,
            "x",
            Number((u.number(x)) / (u.number(u.get(this, "scaleFactor")?))),
        )?;
        u.set(
            u.get(this, "crosshair")?,
            "y",
            Number((u.number(y)) / (u.number(u.get(this, "scaleFactor")?))),
        )?;
        Ok(Undefined)
    }

    fn sort_effects(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "effectsDepth")?,
            "sortOn",
            &[u.text("depth"), u.get(u.class("Array")?, "DESCENDING")?],
        )?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["effectsDepth", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                u.get(this, "effectContainer")?,
                "setChildIndex",
                &[
                    u.at(
                        u.get(this, "effectsDict")?,
                        u.get(u.at(u.get(this, "effectsDepth")?, i)?, "target")?,
                    )?,
                    i,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn create_grid(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "addChild", &[u.get(this, "grid_sprite")?])?;
        let gr = u.path(this, &["grid_sprite", "graphics"])?;
        u.send(gr, "clear", &[])?;
        u.send(
            gr,
            "lineStyle",
            &[Number(1.0), Number(6946681.0), Number(1.0), Flag(false)],
        )?;
        let hh = Number(f64::from(u.int(u.get(this, "stageHeight")?)));
        let ww = Number(f64::from(u.int(u.get(this, "stageWidth")?)));
        _ = Number(f64::from(u.int(Number(50.0))));
        u.send(gr, "moveTo", &[Number(50.0), Number(0.0)])?;
        u.send(gr, "lineTo", &[Number(50.0), hh])?;
        let mut pos_x = Number(f64::from(u.int(Number((u.number(ww)) / (2.0)))));
        u.send(gr, "moveTo", &[pos_x, Number(0.0)])?;
        u.send(gr, "lineTo", &[pos_x, hh])?;
        pos_x = Number(f64::from(u.int(Number((u.number(ww)) - (50.0)))));
        u.send(gr, "moveTo", &[pos_x, Number(0.0)])?;
        u.send(gr, "lineTo", &[pos_x, hh])?;
        let mut pos_y = Number(f64::from(u.int(Number(50.0))));
        u.send(gr, "moveTo", &[Number(0.0), pos_y])?;
        u.send(gr, "lineTo", &[ww, pos_y])?;
        pos_y = Number(f64::from(u.int(Number((u.number(hh)) / (3.0)))));
        u.send(gr, "moveTo", &[Number(0.0), pos_y])?;
        u.send(gr, "lineTo", &[ww, pos_y])?;
        pos_y = Number(f64::from(u.int(Number((u.number(hh)) / (2.0)))));
        u.send(gr, "moveTo", &[Number(0.0), pos_y])?;
        u.send(gr, "lineTo", &[ww, pos_y])?;
        pos_y = Number(f64::from(
            u.int(Number((u.number(hh)) - ((u.number(hh)) / (3.0)))),
        ));
        u.send(gr, "moveTo", &[Number(0.0), pos_y])?;
        u.send(gr, "lineTo", &[ww, pos_y])?;
        pos_y = Number(f64::from(u.int(Number((u.number(hh)) - (50.0)))));
        u.send(gr, "moveTo", &[Number(0.0), pos_y])?;
        u.send(gr, "lineTo", &[ww, pos_y])?;
        Ok(Undefined)
    }

    fn get_stage_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["stage", "stageWidth"])?))
                / (u.number(u.get(this, "scaleFactor")?)),
        )))))
    }

    fn get_stage_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["stage", "stageHeight"])?))
                / (u.number(u.get(this, "scaleFactor")?)),
        )))))
    }

    fn on_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            Number(
                (u.number(u.path(this, &["stage", "stageWidth"])?))
                    / (u.number(u.path(this, &["stage", "stageHeight"])?)),
            ),
            Number(1.85),
            Comparison::Less,
        ) {
            u.set(
                this,
                "scaleFactor",
                Number(
                    (u.number(u.path(this, &["stage", "stageWidth"])?))
                        / (u.number(u.get(this, "_superWidth")?)),
                ),
            )?;
        } else {
            u.set(
                this,
                "scaleFactor",
                Number(
                    (u.number(u.path(this, &["stage", "stageHeight"])?))
                        / (u.number(u.get(this, "_superHeight")?)),
                ),
            )?;
        }
        u.set(this, "scaleX", u.get(this, "scaleFactor")?)?;
        u.set(this, "scaleY", u.get(this, "scaleFactor")?)?;
        if u.truth(u.get(this, "_stageLayer")?) {
            u.set(
                u.get(this, "_stageLayer")?,
                "scaleX",
                u.set(
                    u.get(this, "_stageLayer")?,
                    "scaleY",
                    Number((1.0) / (u.number(u.get(this, "scaleFactor")?))),
                )?,
            )?;
        }
        u.send(
            u.get(this, "layout")?,
            "setScaleFactor",
            &[u.get(this, "scaleFactor")?],
        )?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleX",
            Number((u.number(u.get(this, "stageWidth")?)) / (1280.0)),
        )?;
        u.set(
            u.get(this, "damageInd")?,
            "scaleY",
            Number((u.number(u.get(this, "stageHeight")?)) / (720.0)),
        )?;
        u.send(this, "placeEffects", &[])?;
        u.send(u.get(this, "_keptLayer")?, "place", &[])?;
        u.send(
            u.get(this, "deathEyes")?,
            "place",
            &[
                u.path(this, &["stage", "stageWidth"])?,
                u.path(this, &["stage", "stageHeight"])?,
            ],
        )?;
        u.send(
            u.get(this, "roundFade")?,
            "place",
            &[
                u.path(this, &["stage", "stageWidth"])?,
                u.path(this, &["stage", "stageHeight"])?,
            ],
        )?;
        u.set(
            u.get(this, "crosshair")?,
            "x",
            Number(
                (u.number(u.plus(
                    Number(f64::from(u.int(Number(
                        (u.number(u.path(this, &["stage", "stageWidth"])?)) / (2.0),
                    )))),
                    Number(0.5),
                ))) / (u.number(u.get(this, "scaleFactor")?)),
            ),
        )?;
        u.set(
            u.get(this, "crosshair")?,
            "y",
            Number(
                (u.number(u.plus(
                    Number(f64::from(u.int(Number(
                        (u.number(u.path(this, &["stage", "stageHeight"])?)) / (2.0),
                    )))),
                    Number(0.5),
                ))) / (u.number(u.get(this, "scaleFactor")?)),
            ),
        )?;
        u.set(
            u.path(this, &["contextInfo2", "layoutData"])?,
            "offsetV",
            Number((u.number(u.get(this, "stageHeight")?)) / (3.0)),
        )?;
        u.set(
            u.path(this, &["damageDebug", "layoutData"])?,
            "offsetV",
            Number((u.number(u.get(this, "stageHeight")?)) / (4.0)),
        )?;
        if u.truth(u.path(this, &["chat", "layoutData"])?) {
            u.set(
                u.path(this, &["chat", "layoutData"])?,
                "offsetV",
                Number(-150.0),
            )?;
        }
        u.send(
            u.get(this, "hud_overlay")?,
            "update",
            &[u.get(this, "scaleFactor")?],
        )?;
        u.set(
            u.get(this, "crosshair")?,
            "scaleX",
            u.set(
                u.get(this, "crosshair")?,
                "scaleY",
                Number((1.0) / (u.number(u.get(this, "scaleFactor")?))),
            )?,
        )?;
        u.set(
            u.get(this, "_profilePanel")?,
            "x",
            Number(
                (f64::from(u.int(Number((u.number(u.get(this, "stageWidth")?)) - (594.0)))))
                    / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "_profilePanel")?,
            "y",
            Number(f64::from(u.int(Number(
                (u.number(u.get(this, "stageHeight")?)) - (120.0),
            )))),
        )?;
        u.send(u.get(this, "layout")?, "reflow", &[])?;
        u.send(this, "placeTopRow", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FREEZE_BAR_WIDTH", Number(120.0))?;
        u.set(this, "REVEALED_ON_MINIMAP", Flag(true))?;
        u.set(this, "REVEAL_POPUP_MS", Number(4000.0))?;
        u.set(this, "NOTICE_SIZE", Number(33.0))?;
        u.set(this, "NOTICE_SHIFT", Number(20.0))?;
        u.set(this, "NOTICE_GAP", Number(6.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_profilePanel",
            u.construct(u.class("HUDProfileSelector")?, &[])?,
        )?;
        u.set(this, "_artefactOfferKey", u.text(""))?;
        u.set(this, "_artefactOfferValue", u.text(""))?;
        u.set(
            this,
            "_nativeContext",
            u.record(&[
                ("text", u.text("")),
                ("value", Number(0.0)),
                ("visible", Flag(true)),
            ]),
        )?;
        u.set(
            this,
            "_itemFactory",
            u.construct(u.class("survarium.item.ItemFactory")?, &[])?,
        )?;
        u.set(
            this,
            "hitmarkContainer",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(this, "effects", u.list(&[]))?;
        u.set(this, "effectsDepth", u.list(&[]))?;
        u.set(
            this,
            "effectsDict",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(
            this,
            "effectContainer",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(
            this,
            "deathEyes",
            u.construct(u.class("survarium.controls.DeathEyes")?, &[])?,
        )?;
        u.set(
            this,
            "roundFade",
            u.construct(u.class("survarium.modes.RoundFade")?, &[])?,
        )?;
        u.set(this, "BLOOD_DRIP1", Number(1.0))?;
        u.set(this, "BLOOD_DRIP2", Number(2.0))?;
        u.set(this, "BLOOD_DRIP3", Number(3.0))?;
        u.set(this, "GRENADE_EFFECT", Number(4.0))?;
        u.set(this, "ammo_size_last", Number(-1.0))?;
        u.set(this, "tempo", Number(0.0))?;
        u.set(this, "_timeout", Number(-1.0))?;
        u.set(this, "_lastMessage", u.text(""))?;
        u.set(this, "_context_distance", Number(0.0))?;
        u.set(this, "_last_rotation", Number(-1.0))?;
        u.set(
            this,
            "_pointsTimer",
            u.construct(u.class("Timer")?, &[Number(3000.0)])?,
        )?;
        u.set(this, "GAME_MODE_TEAMDEATHMATCH", Number(4.0))?;
        u.set(this, "GAME_MODE_RESEARCH", Number(5.0))?;
        u.set(this, "GAME_MODE_FREE_FOR_ALL", Number(8.0))?;
        u.set(
            this,
            "_ffaProgress",
            u.construct(u.class("survarium.modes.FfaProgress")?, &[])?,
        )?;
        u.set(this, "GAME_MODE_CATCH_BATTERY", Number(19.0))?;
        u.set(this, "GAME_MODE_ARMS_RACE", Number(20.0))?;
        u.set(this, "GAME_MODE_ARTEFACT_HUNT", Number(13.0))?;
        u.set(this, "_researchX", Number(0.0))?;
        u.set(
            this,
            "_researchY",
            u.get(u.class("survarium.controls.ResearchUnits")?, "TOP")?,
        )?;
        u.set(this, "grid_sprite", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "_superHeight", Number(1080.0))?;
        u.set(this, "_superWidth", Number(1920.0))?;
        u.set(
            this,
            "_messageShift",
            u.get(u.class("HUD")?, "NOTICE_SHIFT")?,
        )?;
        u.set(
            this,
            "_messagesFloor",
            u.get(u.class("Number")?, "NEGATIVE_INFINITY")?,
        )?;
        u.set(
            this,
            "_revealNotice",
            u.construct(u.class("survarium.modes.RevealNotice")?, &[])?,
        )?;
        u.set(
            this,
            "_frozen",
            u.get(u.class("survarium.modes.FrozenPlaces")?, "NONE")?,
        )?;
        u.set(
            this,
            "_revealed",
            u.get(u.class("survarium.modes.RevealedPlaces")?, "NONE")?,
        )?;
        u.set(this, "_pregameText", u.text(""))?;
        u.set(this, "_minimapPosition", Number(1.0))?;
        u.set(this, "LADDER_KILLS", Number(31.0))?;
        u.base_init(this, "MovieClip", &[])?;
        if u.truth(u.get(this, "stage")?) {
            u.send(this, "start", &[Flag(true)])?;
        } else {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                    u.get(this, "onAddedToStage")?,
                ],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod hud_item_black_market_medkit {
    use super::*;
    pub const HUD_ITEM_BLACK_MARKET_MEDKIT: Panel = Panel {
        name: "HudItemBlackMarketMedkit",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(171.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(83.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod hud_item_double_cylinder {
    use super::*;
    pub const HUD_ITEM_DOUBLE_CYLINDER: Panel = Panel {
        name: "HudItemDoubleCylinder",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(171.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(83.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod hud_item_military_medkit {
    use super::*;
    pub const HUD_ITEM_MILITARY_MEDKIT: Panel = Panel {
        name: "HudItemMilitaryMedkit",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(171.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(83.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod hud_item_science_medkit {
    use super::*;
    pub const HUD_ITEM_SCIENCE_MEDKIT: Panel = Panel {
        name: "HudItemScienceMedkit",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(171.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(83.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod hud_items {
    use super::*;
    pub const HUD_ITEMS: Panel = Panel {
        name: "hudItems",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(342.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2048.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub const HUD_PAPER_DOLL: Panel = Panel {
    name: "HUDPaperDoll",
    base: "survarium.paperdoll.PaperDollHUD",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const HUD_PLAYER_INFO: Panel = Panel {
    name: "HUDPlayerInfo",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("ammoInd", Kind::Reference),
        Field("statminaProgress", Kind::Reference),
        Field("criticalInd", Kind::Reference),
    ],
    start: None,
    create: None,
};

pub const HUD_PLAYER_PROFILE: Panel = Panel {
    name: "HUDPlayerProfile",
    base: "survarium.controls.PlayerProfileBase",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod hud_quests_tile_list {
    use super::*;
    pub const HUD_QUESTS_TILE_LIST: Panel = Panel {
        name: "HudQuestsTileList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tileList", Kind::Reference),
            Method(
                "__setProp_tileList_HudQuestsTileList_",
                __set_prop_tile_list_hud_quests_tile_list_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_tile_list_hud_quests_tile_list_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tileList")?,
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

        u.set(u.get(this, "tileList")?, "columnWidth", Number(62.0))?;
        u.set(u.get(this, "tileList")?, "direction", u.text("horizontal"))?;
        u.set(u.get(this, "tileList")?, "enabled", Flag(true))?;
        u.set(u.get(this, "tileList")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "tileList")?, "externalColumnCount", Number(0.0))?;
        u.set(u.get(this, "tileList")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "tileList")?,
            "itemRendererName",
            u.text("SrvQustListRenderer"),
        )?;
        u.set(
            u.get(this, "tileList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "tileList")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "tileList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "tileList")?, "rowHeight", Number(85.0))?;
        u.set(u.get(this, "tileList")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "tileList")?, "visible", Flag(true))?;
        u.set(u.get(this, "tileList")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tileList")?,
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
        u.send(this, "__setProp_tileList_HudQuestsTileList_", &[])?;
        Ok(Undefined)
    }
}

pub mod hud_tasks_tile_list {
    use super::*;
    pub const HUD_TASKS_TILE_LIST: Panel = Panel {
        name: "HudTasksTileList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tileList", Kind::Reference),
            Method(
                "__setProp_tileList_HudTasksTileList_",
                __set_prop_tile_list_hud_tasks_tile_list_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_tile_list_hud_tasks_tile_list_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tileList")?,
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

        u.set(u.get(this, "tileList")?, "columnWidth", Number(353.0))?;
        u.set(u.get(this, "tileList")?, "direction", u.text("horizontal"))?;
        u.set(u.get(this, "tileList")?, "enabled", Flag(true))?;
        u.set(u.get(this, "tileList")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "tileList")?, "externalColumnCount", Number(0.0))?;
        u.set(u.get(this, "tileList")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "tileList")?,
            "itemRendererName",
            u.text("TaskRenderer"),
        )?;
        u.set(
            u.get(this, "tileList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "tileList")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "tileList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "tileList")?, "rowHeight", Number(85.0))?;
        u.set(u.get(this, "tileList")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "tileList")?, "visible", Flag(true))?;
        u.set(u.get(this, "tileList")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tileList")?,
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
        u.send(this, "__setProp_tileList_HudTasksTileList_", &[])?;
        Ok(Undefined)
    }
}

pub const ITEM_RENDERER_HUD: Panel = Panel {
    name: "ItemRendererHUD",
    base: "survarium.controls.ItemRendererText",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const ITEM_RENDERER_HUDQ_SLOT: Panel = Panel {
    name: "ItemRendererHUDQSlot",
    base: "survarium.controls.ItemRendererTextQSlot",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod kit_equipment_icons {
    use super::*;
    pub const KIT_EQUIPMENT_ICONS: Panel = Panel {
        name: "KitEquipmentIcons",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(1290.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(924.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod kit_item_icons {
    use super::*;
    pub const KIT_ITEM_ICONS: Panel = Panel {
        name: "KitItemIcons",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(1032.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(924.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod kit_weapon_icons {
    use super::*;
    pub const KIT_WEAPON_ICONS: Panel = Panel {
        name: "KitWeaponIcons",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(1024.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(1364.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod list_button {
    use super::*;
    pub const LIST_BUTTON: Panel = Panel {
        name: "ListButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame27", frame27),
            Method("frame35", frame35),
            Method("frame45", frame45),
            Method("frame46", frame46),
            Method("frame55", frame55),
            Method("frame65", frame65),
            Method("frame75", frame75),
            Method("frame85", frame85),
            Method("frame95", frame95),
            Method("frame105", frame105),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame27(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame35(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame45(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame46(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame55(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame65(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame75(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame85(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame95(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame105(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(26.0),
                u.get(this, "frame27")?,
                Number(34.0),
                u.get(this, "frame35")?,
                Number(44.0),
                u.get(this, "frame45")?,
                Number(45.0),
                u.get(this, "frame46")?,
                Number(54.0),
                u.get(this, "frame55")?,
                Number(64.0),
                u.get(this, "frame65")?,
                Number(74.0),
                u.get(this, "frame75")?,
                Number(84.0),
                u.get(this, "frame85")?,
                Number(94.0),
                u.get(this, "frame95")?,
                Number(104.0),
                u.get(this, "frame105")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod main_scene {
    use super::*;
    pub const MAIN_SCENE: Panel = Panel {
        name: "MainScene",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("activeMatchMaking", Kind::Boolean),
            Field("isShift", Kind::Boolean),
            Field("showDebugInfo", Kind::Boolean),
            Field("stage", Kind::Reference),
            Field("activeWindow", Kind::Reference),
            Field("activePop", Kind::Reference),
            Field("activeComponent", Kind::Reference),
            Field("layout", Kind::Reference),
            Field("relocateItem", Kind::Reference),
            Field("scaleFactor", Kind::Number),
            Field("textStyleSheet", Kind::Reference),
            Field("buyFunction", Kind::Reference),
            Field("_timer", Kind::Reference),
            Method("getTimerInstance", get_timer_instance),
            Read("stageWidth", get_stage_width),
            Read("stageHeight", get_stage_height),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn get_timer_instance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_timer")
    }

    fn get_stage_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "stage")?)) {
            return Ok(Number(0.0));
        }
        Ok(Number(
            (u.number(u.path(this, &["stage", "stage", "stageWidth"])?))
                / (u.number(u.path(this, &["stage", "scaleX"])?)),
        ))
    }

    fn get_stage_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "stage")?)) {
            return Ok(Number(0.0));
        }
        Ok(Number(
            (u.number(u.path(this, &["stage", "stage", "stageHeight"])?))
                / (u.number(u.path(this, &["stage", "scaleY"])?)),
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_timer",
            u.construct(u.class("Timer")?, &[Number(1000.0)])?,
        )?;
        Ok(Undefined)
    }
}

pub mod map_06 {
    use super::*;
    pub const MAP_06: Panel = Panel {
        name: "Map_06",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod map_07 {
    use super::*;
    pub const MAP_07: Panel = Panel {
        name: "Map_07",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod map_08 {
    use super::*;
    pub const MAP_08: Panel = Panel {
        name: "Map_08",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod map_09 {
    use super::*;
    pub const MAP_09: Panel = Panel {
        name: "Map_09",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod message_renderer {
    use super::*;
    pub const MESSAGE_RENDERER: Panel = Panel {
        name: "MessageRenderer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textContainer", Kind::Reference),
            Method("clear", clear),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["textContainer", "textField"])?,
            "defaultTextFormat",
            u.send(
                u.path(this, &["textContainer", "textField"])?,
                "getTextFormat",
                &[],
            )?,
        )?;
        u.set(
            u.path(this, &["textContainer", "textField"])?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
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

pub mod mine_minimap_tab {
    use super::*;
    pub const MINE_MINIMAP_TAB: Panel = Panel {
        name: "MineMinimapTab",
        base: "survarium.controls.Minimap",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.Minimap", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod minimap_base {
    use super::*;
    pub const MINIMAP_BASE: Panel = Panel {
        name: "minimap_base",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_bv11 {
    use super::*;
    pub const MINIMAP_BV11: Panel = Panel {
        name: "minimap_bv11",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_cop_close_combat {
    use super::*;
    pub const MINIMAP_COP_CLOSE_COMBAT: Panel = Panel {
        name: "minimap_cop_close_combat",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_cs_mp_bath {
    use super::*;
    pub const MINIMAP_CS_MP_BATH: Panel = Panel {
        name: "minimap_cs_mp_bath",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_cs_mp_firestation {
    use super::*;
    pub const MINIMAP_CS_MP_FIRESTATION: Panel = Panel {
        name: "minimap_cs_mp_firestation",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_cs_mp_military_1 {
    use super::*;
    pub const MINIMAP_CS_MP_MILITARY_1: Panel = Panel {
        name: "minimap_cs_mp_military_1",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_cs_mp_rembasa {
    use super::*;
    pub const MINIMAP_CS_MP_REMBASA: Panel = Panel {
        name: "minimap_cs_mp_rembasa",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_cs_training_camp {
    use super::*;
    pub const MINIMAP_CS_TRAINING_CAMP: Panel = Panel {
        name: "minimap_cs_training_camp",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_fort {
    use super::*;
    pub const MINIMAP_FORT: Panel = Panel {
        name: "minimap_fort",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(458.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(458.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_rudnya {
    use super::*;
    pub const MINIMAP_RUDNYA: Panel = Panel {
        name: "minimap_rudnya",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(567.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(567.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_school {
    use super::*;
    pub const MINIMAP_SCHOOL: Panel = Panel {
        name: "minimap_school",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(458.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(458.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_shooting_range {
    use super::*;
    pub const MINIMAP_SHOOTING_RANGE: Panel = Panel {
        name: "minimap_shooting_range",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_soc_ug_depository {
    use super::*;
    pub const MINIMAP_SOC_UG_DEPOSITORY: Panel = Panel {
        name: "minimap_soc_ug_depository",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_soc_ug_station {
    use super::*;
    pub const MINIMAP_SOC_UG_STATION: Panel = Panel {
        name: "minimap_soc_ug_station",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_v021d_level_03 {
    use super::*;
    pub const MINIMAP_V021D_LEVEL_03: Panel = Panel {
        name: "minimap_v021d_level_03",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_v021d_level_05 {
    use super::*;
    pub const MINIMAP_V021D_LEVEL_05: Panel = Panel {
        name: "minimap_v021d_level_05",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(458.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(458.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_v021d_level_06 {
    use super::*;
    pub const MINIMAP_V021D_LEVEL_06: Panel = Panel {
        name: "minimap_v021d_level_06",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_v044a_level_09 {
    use super::*;
    pub const MINIMAP_V044A_LEVEL_09: Panel = Panel {
        name: "minimap_v044a_level_09",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod minimap_zavod {
    use super::*;
    pub const MINIMAP_ZAVOD: Panel = Panel {
        name: "minimap_zavod",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(458.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(458.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod minimap_zv11e {
    use super::*;
    pub const MINIMAP_ZV11E: Panel = Panel {
        name: "minimap_zv11e",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(512.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(512.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub const MSSAGE_CONTAINER: Panel = Panel {
    name: "mssageContainer",
    base: "survarium.chat.MessageLogList",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const PLAYER_BLUE: Panel = Panel {
    name: "PlayerBlue",
    base: "survarium.controls.MinimapObjectPlayer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const PLAYER_CARRY: Panel = Panel {
    name: "PlayerCarry",
    base: "survarium.controls.MinimapObjectPlayer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const PLAYER_FLAG: Panel = Panel {
    name: "PlayerFlag",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod player_list_renderer {
    use super::*;
    pub const PLAYER_LIST_RENDERER: Panel = Panel {
        name: "PlayerListRenderer",
        base: "survarium.controls.PlayerListRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method(
                "__setProp_ui_name_PlayerListRenderer_name_0",
                __set_prop_ui_name_player_list_renderer_name_0,
            ),
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame11", frame11),
            Method("frame20", frame20),
            Method("frame21", frame21),
            Method("frame30", frame30),
            Method("frame31", frame31),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_ui_name_player_list_renderer_name_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "ui_name")?,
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

        u.set(u.get(this, "ui_name")?, "text", u.text(""))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "ui_name")?,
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

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame11(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame21(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame31(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.PlayerListRenderer", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(10.0),
                u.get(this, "frame11")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(20.0),
                u.get(this, "frame21")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(30.0),
                u.get(this, "frame31")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        u.send(this, "__setProp_ui_name_PlayerListRenderer_name_0", &[])?;
        Ok(Undefined)
    }
}

pub mod player_listz {
    use super::*;
    pub const PLAYER_LISTZ: Panel = Panel {
        name: "PlayerListz",
        base: "survarium.controls.PlayerList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method(
                "__setProp_team2list_PlayerListz_team2_0",
                __set_prop_team2list_player_listz_team2_0,
            ),
            Method(
                "__setProp_team1list_PlayerListz_team1_0",
                __set_prop_team1list_player_listz_team1_0,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_team2list_player_listz_team2_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team2list")?,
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

        u.set(u.get(this, "team2list")?, "enabled", Flag(true))?;
        u.set(u.get(this, "team2list")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "team2list")?, "focusable", Flag(false))?;
        u.set(
            u.get(this, "team2list")?,
            "itemRendererName",
            u.text("PlayerListRenderer"),
        )?;
        u.set(
            u.get(this, "team2list")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "team2list")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "team2list")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "team2list")?, "rowHeight", Number(30.0))?;
        u.set(u.get(this, "team2list")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "team2list")?, "visible", Flag(true))?;
        u.set(u.get(this, "team2list")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team2list")?,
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

    fn __set_prop_team1list_player_listz_team1_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team1list")?,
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

        u.set(u.get(this, "team1list")?, "enabled", Flag(true))?;
        u.set(u.get(this, "team1list")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "team1list")?, "focusable", Flag(false))?;
        u.set(
            u.get(this, "team1list")?,
            "itemRendererName",
            u.text("PlayerListRenderer"),
        )?;
        u.set(
            u.get(this, "team1list")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "team1list")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "team1list")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "team1list")?, "rowHeight", Number(30.0))?;
        u.set(u.get(this, "team1list")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "team1list")?, "visible", Flag(true))?;
        u.set(u.get(this, "team1list")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "team1list")?,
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

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.PlayerList", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        u.send(this, "__setProp_team2list_PlayerListz_team2_0", &[])?;
        u.send(this, "__setProp_team1list_PlayerListz_team1_0", &[])?;
        Ok(Undefined)
    }
}

pub const PLAYER_LOCAL: Panel = Panel {
    name: "PlayerLocal",
    base: "survarium.controls.MinimapObjectPlayer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod player_red {
    use super::*;
    pub const PLAYER_RED: Panel = Panel {
        name: "PlayerRed",
        base: "survarium.controls.MinimapObjectPlayer",
        interfaces: &[],
        shared: &[],
        instance: &[Read("nameColor", get_name_color)],
        start: None,
        create: None,
    };

    fn get_name_color(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(16711680.0)) as u32)))
    }
}

pub const PLAYER_SQUAD: Panel = Panel {
    name: "PlayerSquad",
    base: "survarium.controls.MinimapObjectPlayer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const PLAYER_SQUAD_CARRY: Panel = Panel {
    name: "PlayerSquadCarry",
    base: "survarium.controls.MinimapObjectPlayer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod queue_size {
    use super::*;
    pub const QUEUE_SIZE: Panel = Panel {
        name: "queueSize",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("pair", Kind::Reference),
            Method("duplet", duplet),
            Method("normal", normal),
        ],
        start: None,
        create: Some(build),
    };

    fn duplet(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        if !(u.truth(u.get(this, "pair")?)) {
            u.set(this, "pair", u.construct(u.class("Shape")?, &[])?)?;
            u.send(
                u.path(this, &["pair", "graphics"])?,
                "lineStyle",
                &[Number(0.7), Number(16777215.0)],
            )?;
            u.send(
                u.path(this, &["pair", "graphics"])?,
                "drawCircle",
                &[Number(6.0), Number(8.0), Number(2.65)],
            )?;
            u.send(u.path(this, &["pair", "graphics"])?, "lineStyle", &[])?;
            u.send(
                u.path(this, &["pair", "graphics"])?,
                "beginFill",
                &[Number(16777215.0)],
            )?;
            u.send(
                u.path(this, &["pair", "graphics"])?,
                "drawCircle",
                &[Number(10.0), Number(8.0), Number(3.0)],
            )?;
            u.send(u.path(this, &["pair", "graphics"])?, "endFill", &[])?;
        }
        u.set(
            u.send(this, "getChildAt", &[Number(1.0)])?,
            "visible",
            Flag(false),
        )?;
        u.send(this, "addChild", &[u.get(this, "pair")?])?;
        Ok(Undefined)
    }

    fn normal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        if (u.truth(u.get(this, "pair")?)) && (u.equals(u.path(this, &["pair", "parent"])?, this)) {
            u.send(this, "removeChild", &[u.get(this, "pair")?])?;
            u.set(
                u.send(this, "getChildAt", &[Number(1.0)])?,
                "visible",
                Flag(true),
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "normal")?,
                Number(1.0),
                u.get(this, "duplet")?,
                Number(2.0),
                u.get(this, "normal")?,
                Number(3.0),
                u.get(this, "normal")?,
                Number(4.0),
                u.get(this, "normal")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod res_ammo {
    use super::*;
    pub const RES_AMMO: Panel = Panel {
        name: "ResAmmo",
        base: "survarium.ammo.AmmoRenderer",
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
        u.base_init(this, "survarium.ammo.AmmoRenderer", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const RESUPPLY_ICON: Panel = Panel {
    name: "ResupplyIcon",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const RESYNC_CONTAINER: Panel = Panel {
    name: "resyncContainer",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const SECTION_RENDERER: Panel = Panel {
    name: "SectionRenderer",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod shown {
    use super::*;
    pub const SHOWN: Panel = Panel {
        name: "Shown",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("text", Kind::String),
            Field("start", Kind::Number),
            Field("until", Kind::Number),
        ],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        let start = Number(u.number(Value::arg(args, 1)));
        let until = Number(u.number(Value::arg(args, 2)));
        u.base_init(this, "Object", &[])?;
        u.set(this, "text", text)?;
        u.set(this, "start", start)?;
        u.set(this, "until", until)?;
        Ok(Undefined)
    }
}

pub const SIMPLE_MAP_OBJECT: Panel = Panel {
    name: "SimpleMapObject",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod small_pd_renderer {
    use super::*;
    pub const SMALL_PD_RENDERER: Panel = Panel {
        name: "SmallPdRenderer",
        base: "survarium.paperdoll.ItemDragSlot",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
            Method("frame90", frame90),
            Method("frame100", frame100),
            Method("frame110", frame110),
            Method("frame120", frame120),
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

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame90(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame100(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame110(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame120(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.paperdoll.ItemDragSlot", &[])?;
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
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
                Number(89.0),
                u.get(this, "frame90")?,
                Number(99.0),
                u.get(this, "frame100")?,
                Number(109.0),
                u.get(this, "frame110")?,
                Number(119.0),
                u.get(this, "frame120")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod small_pd_renderer_q_slot {
    use super::*;
    pub const SMALL_PD_RENDERER_Q_SLOT: Panel = Panel {
        name: "SmallPdRendererQSlot",
        base: "survarium.paperdoll.ItemDragSlot",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
            Method("frame90", frame90),
            Method("frame100", frame100),
            Method("frame110", frame110),
            Method("frame120", frame120),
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

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame90(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame100(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame110(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame120(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.paperdoll.ItemDragSlot", &[])?;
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
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
                Number(89.0),
                u.get(this, "frame90")?,
                Number(99.0),
                u.get(this, "frame100")?,
                Number(109.0),
                u.get(this, "frame110")?,
                Number(119.0),
                u.get(this, "frame120")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const SPAWN_ICON: Panel = Panel {
    name: "SpawnIcon",
    base: "survarium.controls.MinimapObjectBasix",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_ammo_indicator {
    use super::*;
    pub const SRV_AMMO_INDICATOR: Panel = Panel {
        name: "SrvAmmoIndicator",
        base: "survarium.ammo.AmmoIndicator",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "ammoAmmount")?,
            "defaultTextFormat",
            u.send(u.get(this, "ammoAmmount")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.ammo.AmmoIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_async_symbol {
    use super::*;
    pub const SRV_ASYNC_SYMBOL: Panel = Panel {
        name: "SrvAsyncSymbol",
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

pub const SRV_CAPTURE_BAR: Panel = Panel {
    name: "SrvCaptureBar",
    base: "survarium.controls.CaptureBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_combat_log_list {
    use super::*;
    pub const SRV_COMBAT_LOG_LIST: Panel = Panel {
        name: "SrvCombatLogList",
        base: "survarium.controls.CombatLogList",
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
        u.base_init(this, "survarium.controls.CombatLogList", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_combat_log_renderer {
    use super::*;
    pub const SRV_COMBAT_LOG_RENDERER: Panel = Panel {
        name: "SrvCombatLogRenderer",
        base: "survarium.controls.CombatLogRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame120", frame120)],
        start: None,
        create: Some(build),
    };

    fn frame120(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.CombatLogRenderer", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(119.0), u.get(this, "frame120")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_container_symbol {
    use super::*;
    pub const SRV_CONTAINER_SYMBOL: Panel = Panel {
        name: "SrvContainerSymbol",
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

pub mod srv_context_info {
    use super::*;
    pub const SRV_CONTEXT_INFO: Panel = Panel {
        name: "SrvContextInfo",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("progress_indicator", Kind::Reference),
            Field("textPoints", Kind::Reference),
            Field("contextText", Kind::Reference),
            Method("frame1", frame1),
        ],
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

pub mod srv_context_info_pregame {
    use super::*;
    pub const SRV_CONTEXT_INFO_PREGAME: Panel = Panel {
        name: "SrvContextInfoPregame",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("premiumMembers", Kind::Reference),
            Field("contextText", Kind::Reference),
            Method("frame1", frame1),
        ],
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

pub mod srv_context_info_pregame_players {
    use super::*;
    pub const SRV_CONTEXT_INFO_PREGAME_PLAYERS: Panel = Panel {
        name: "SrvContextInfoPregamePlayers",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("frame1", frame1),
        ],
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

pub mod srv_context_message {
    use super::*;
    pub const SRV_CONTEXT_MESSAGE: Panel = Panel {
        name: "SrvContextMessage",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mc_text", Kind::Reference),
            Method("frame15", frame15),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame15(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(14.0),
                u.get(this, "frame15")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_context_message3 {
    use super::*;
    pub const SRV_CONTEXT_MESSAGE3: Panel = Panel {
        name: "SrvContextMessage3",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mc_text", Kind::Reference),
            Field("fontSize", Kind::Any),
            Method("frame1", frame1),
            Method("frame15", frame15),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame15(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(14.0),
                u.get(this, "frame15")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_critical_indicator {
    use super::*;
    pub const SRV_CRITICAL_INDICATOR: Panel = Panel {
        name: "SrvCriticalIndicator",
        base: "survarium.controls.CriticalIndicator",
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
        u.base_init(this, "survarium.controls.CriticalIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const SRV_CROSSHAIR: Panel = Panel {
    name: "SrvCrosshair",
    base: "survarium.controls.Crosshair",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_damage_indicator {
    use super::*;
    pub const SRV_DAMAGE_INDICATOR: Panel = Panel {
        name: "SrvDamageIndicator",
        base: "survarium.controls.DamageIndicator",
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
        u.base_init(this, "survarium.controls.DamageIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const SRV_DEBUG_DAMAGE: Panel = Panel {
    name: "SrvDebugDamage",
    base: "survarium.debug.Damage",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_game_chat {
    use super::*;
    pub const SRV_GAME_CHAT: Panel = Panel {
        name: "SrvGameChat",
        base: "survarium.chat.GameChat",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method(
                "__setProp_text_inpput_SrvGameChat_Layer1_0",
                __set_prop_text_inpput_srv_game_chat_layer1_0,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_text_inpput_srv_game_chat_layer1_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "text_inpput")?,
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

        u.set(u.get(this, "text_inpput")?, "actAsButton", Flag(true))?;
        u.set(
            u.get(this, "text_inpput")?,
            "defaultText",
            u.text("enter message"),
        )?;
        u.set(
            u.get(this, "text_inpput")?,
            "displayAsPassword",
            Flag(false),
        )?;
        u.set(u.get(this, "text_inpput")?, "editable", Flag(true))?;
        u.set(u.get(this, "text_inpput")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "text_inpput")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "text_inpput")?, "focusable", Flag(true))?;
        u.set(u.get(this, "text_inpput")?, "maxChars", Number(120.0))?;
        u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
        u.set(u.get(this, "text_inpput")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "text_inpput")?,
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

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.set(u.get(this, "text_inpput")?, "defaultText", u.text(""))?;
        u.set(
            u.get(this, "textFieldName")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "textFieldName")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.chat.GameChat", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        u.send(this, "__setProp_text_inpput_SrvGameChat_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub const SRV_HUD_OVERLAY: Panel = Panel {
    name: "SrvHudOverlay",
    base: "survarium.controls.HUD_overlay",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_match_progress {
    use super::*;
    pub const SRV_MATCH_PROGRESS: Panel = Panel {
        name: "SrvMatchProgress",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("team2LastPlayers", Kind::Reference),
            Field("team1Progress", Kind::Reference),
            Field("team1LastPlayers", Kind::Reference),
            Field("art_teams", Kind::Reference),
            Field("match_time_2_tdm", Kind::Reference),
            Field("team2Progress", Kind::Reference),
            Field("match_time_2", Kind::Reference),
            Field("team_2_score", Kind::Reference),
            Field("team_1_score", Kind::Reference),
            Field("team_2_progress", Kind::Reference),
            Field("respawn_time", Kind::Reference),
            Field("capture_progress_bar", Kind::Reference),
            Field("capture_progress_bar_team_2", Kind::Reference),
            Field("team_1_progress", Kind::Reference),
            Field("capture_progress_bar_team_1", Kind::Reference),
            Field("team_1", Kind::Reference),
            Field("team_2", Kind::Reference),
            Field("__setPropDict", Kind::Reference),
            Field("__lastFrameProp", Kind::Int),
            Method(
                "__setProp_capture_progress_bar_team_1_progress_indicator_sprite_movies_0",
                __set_prop_capture_progress_bar_team_1_progress_indicator_sprite_movies_0,
            ),
            Method(
                "__setProp_capture_progress_bar_team_2_progress_indicator_sprite_movies_0",
                __set_prop_capture_progress_bar_team_2_progress_indicator_sprite_movies_0,
            ),
            Method(
                "__setProp_respawn_time_progress_indicator_sprite_movies_2",
                __set_prop_respawn_time_progress_indicator_sprite_movies_2,
            ),
            Method(
                "__setProp_team_1_progress_indicator_sprite_movies_2",
                __set_prop_team_1_progress_indicator_sprite_movies_2,
            ),
            Method(
                "__setProp_team_2_progress_indicator_sprite_movies_2",
                __set_prop_team_2_progress_indicator_sprite_movies_2,
            ),
            Method(
                "__setProp_team_2_score_progress_indicator_sprite_movies_4",
                __set_prop_team_2_score_progress_indicator_sprite_movies_4,
            ),
            Method(
                "__setProp_team1LastPlayers_progress_indicator_sprite_movies_4",
                __set_prop_team1_last_players_progress_indicator_sprite_movies_4,
            ),
            Method(
                "__setProp_team2LastPlayers_progress_indicator_sprite_movies_4",
                __set_prop_team2_last_players_progress_indicator_sprite_movies_4,
            ),
            Method(
                "__setProp_team_1_score_progress_indicator_sprite_movies_4",
                __set_prop_team_1_score_progress_indicator_sprite_movies_4,
            ),
            Method("__setProp_handler", __set_prop_handler),
            Method("frame1", frame1),
            Method("frame2", frame2),
            Method("frame3", frame3),
            Method("frame5", frame5),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_capture_progress_bar_team_1_progress_indicator_sprite_movies_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "capture_progress_bar_team_1")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "capture_progress_bar_team_1")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "capture_progress_bar_team_1")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "capture_progress_bar_team_1")?,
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
                u.get(this, "capture_progress_bar_team_1")?,
                "enabled",
                Flag(true),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_1")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_1")?,
                "maximum",
                Number(100.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_1")?,
                "minimum",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_1")?,
                "value",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_1")?,
                "visible",
                Flag(true),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "capture_progress_bar_team_1")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_capture_progress_bar_team_2_progress_indicator_sprite_movies_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "capture_progress_bar_team_2")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "capture_progress_bar_team_2")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "capture_progress_bar_team_2")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "capture_progress_bar_team_2")?,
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
                u.get(this, "capture_progress_bar_team_2")?,
                "enabled",
                Flag(true),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_2")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_2")?,
                "maximum",
                Number(100.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_2")?,
                "minimum",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_2")?,
                "value",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "capture_progress_bar_team_2")?,
                "visible",
                Flag(true),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "capture_progress_bar_team_2")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_respawn_time_progress_indicator_sprite_movies_2(
        u: &dyn Ui,
        this: Value,
        args: &[Value],
    ) -> Reply {
        let cur_frame = Number(f64::from(u.int(Value::arg(args, 0))));
        if (((!u.get(this, "respawn_time")?.missing())
            && (u.compare(cur_frame, Number(3.0), Comparison::GreaterEqual)))
            && (u.compare(cur_frame, Number(5.0), Comparison::LessEqual)))
            && ((u
                .at(u.get(this, "__setPropDict")?, u.get(this, "respawn_time")?)?
                .missing())
                || (!((u.compare(
                    Number(f64::from(u.int(u.at(
                        u.get(this, "__setPropDict")?,
                        u.get(this, "respawn_time")?,
                    )?))),
                    Number(3.0),
                    Comparison::GreaterEqual,
                )) && (u.compare(
                    Number(f64::from(u.int(u.at(
                        u.get(this, "__setPropDict")?,
                        u.get(this, "respawn_time")?,
                    )?))),
                    Number(5.0),
                    Comparison::LessEqual,
                )))))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "respawn_time")?,
                cur_frame,
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "respawn_time")?,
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

            u.set(u.get(this, "respawn_time")?, "autoSize", u.text("center"))?;
            u.set(u.get(this, "respawn_time")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "respawn_time")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "respawn_time")?, "text", u.text(""))?;
            u.set(u.get(this, "respawn_time")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "respawn_time")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team_1_progress_indicator_sprite_movies_2(
        u: &dyn Ui,
        this: Value,
        args: &[Value],
    ) -> Reply {
        let cur_frame = Number(f64::from(u.int(Value::arg(args, 0))));
        if (((!u.get(this, "team_1")?.missing())
            && (u.compare(cur_frame, Number(3.0), Comparison::GreaterEqual)))
            && (u.compare(cur_frame, Number(4.0), Comparison::LessEqual)))
            && ((u
                .at(u.get(this, "__setPropDict")?, u.get(this, "team_1")?)?
                .missing())
                || (!((u.compare(
                    Number(f64::from(u.int(
                        u.at(u.get(this, "__setPropDict")?, u.get(this, "team_1")?)?,
                    ))),
                    Number(3.0),
                    Comparison::GreaterEqual,
                )) && (u.compare(
                    Number(f64::from(u.int(
                        u.at(u.get(this, "__setPropDict")?, u.get(this, "team_1")?)?,
                    ))),
                    Number(4.0),
                    Comparison::LessEqual,
                )))))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team_1")?,
                cur_frame,
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_1")?,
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

            u.set(u.get(this, "team_1")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "team_1")?, "enabled", Flag(true))?;
            u.set(u.get(this, "team_1")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "team_1")?, "text", u.text(""))?;
            u.set(u.get(this, "team_1")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_1")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team_2_progress_indicator_sprite_movies_2(
        u: &dyn Ui,
        this: Value,
        args: &[Value],
    ) -> Reply {
        let cur_frame = Number(f64::from(u.int(Value::arg(args, 0))));
        if (((!u.get(this, "team_2")?.missing())
            && (u.compare(cur_frame, Number(3.0), Comparison::GreaterEqual)))
            && (u.compare(cur_frame, Number(4.0), Comparison::LessEqual)))
            && ((u
                .at(u.get(this, "__setPropDict")?, u.get(this, "team_2")?)?
                .missing())
                || (!((u.compare(
                    Number(f64::from(u.int(
                        u.at(u.get(this, "__setPropDict")?, u.get(this, "team_2")?)?,
                    ))),
                    Number(3.0),
                    Comparison::GreaterEqual,
                )) && (u.compare(
                    Number(f64::from(u.int(
                        u.at(u.get(this, "__setPropDict")?, u.get(this, "team_2")?)?,
                    ))),
                    Number(4.0),
                    Comparison::LessEqual,
                )))))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team_2")?,
                cur_frame,
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_2")?,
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

            u.set(u.get(this, "team_2")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "team_2")?, "enabled", Flag(true))?;
            u.set(u.get(this, "team_2")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "team_2")?, "text", u.text(""))?;
            u.set(u.get(this, "team_2")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_2")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team_2_score_progress_indicator_sprite_movies_4(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "team_2_score")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "team_2_score")?,
                )?))),
                Number(5.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team_2_score")?,
                Number(5.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_2_score")?,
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

            u.set(u.get(this, "team_2_score")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "team_2_score")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "team_2_score")?, "maximum", Number(15.0))?;
            u.set(u.get(this, "team_2_score")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "team_2_score")?, "value", Number(0.0))?;
            u.set(u.get(this, "team_2_score")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_2_score")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team1_last_players_progress_indicator_sprite_movies_4(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "team1LastPlayers")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "team1LastPlayers")?,
                )?))),
                Number(5.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team1LastPlayers")?,
                Number(5.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team1LastPlayers")?,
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

            u.set(u.get(this, "team1LastPlayers")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "team1LastPlayers")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "team1LastPlayers")?, "maximum", Number(16.0))?;
            u.set(u.get(this, "team1LastPlayers")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "team1LastPlayers")?, "value", Number(0.0))?;
            u.set(u.get(this, "team1LastPlayers")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team1LastPlayers")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team2_last_players_progress_indicator_sprite_movies_4(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "team2LastPlayers")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "team2LastPlayers")?,
                )?))),
                Number(5.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team2LastPlayers")?,
                Number(5.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team2LastPlayers")?,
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

            u.set(u.get(this, "team2LastPlayers")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "team2LastPlayers")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "team2LastPlayers")?, "maximum", Number(16.0))?;
            u.set(u.get(this, "team2LastPlayers")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "team2LastPlayers")?, "value", Number(0.0))?;
            u.set(u.get(this, "team2LastPlayers")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team2LastPlayers")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_team_1_score_progress_indicator_sprite_movies_4(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "team_1_score")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "team_1_score")?,
                )?))),
                Number(5.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "team_1_score")?,
                Number(5.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_1_score")?,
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

            u.set(u.get(this, "team_1_score")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "team_1_score")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "team_1_score")?, "maximum", Number(15.0))?;
            u.set(u.get(this, "team_1_score")?, "minimum", Number(0.0))?;
            u.set(u.get(this, "team_1_score")?, "value", Number(0.0))?;
            u.set(u.get(this, "team_1_score")?, "visible", Flag(false))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "team_1_score")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_handler(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let cur_frame = Number(f64::from(u.int(u.get(this, "currentFrame")?)));
        if u.equals(u.get(this, "__lastFrameProp")?, cur_frame) {
            return Ok(Undefined);
        }
        u.set(this, "__lastFrameProp", cur_frame)?;
        u.send(
            this,
            "__setProp_respawn_time_progress_indicator_sprite_movies_2",
            &[cur_frame],
        )?;
        u.send(
            this,
            "__setProp_team_1_progress_indicator_sprite_movies_2",
            &[cur_frame],
        )?;
        u.send(
            this,
            "__setProp_team_2_progress_indicator_sprite_movies_2",
            &[cur_frame],
        )?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "__setProp_capture_progress_bar_team_2_progress_indicator_sprite_movies_0",
            &[],
        )?;
        u.send(
            this,
            "__setProp_capture_progress_bar_team_1_progress_indicator_sprite_movies_0",
            &[],
        )?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame2(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "team_1")?, "visible", Flag(false))?;
        u.set(u.get(this, "team_2")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn frame5(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "__setProp_team_1_score_progress_indicator_sprite_movies_4",
            &[],
        )?;
        u.send(
            this,
            "__setProp_team2LastPlayers_progress_indicator_sprite_movies_4",
            &[],
        )?;
        u.send(
            this,
            "__setProp_team1LastPlayers_progress_indicator_sprite_movies_4",
            &[],
        )?;
        u.send(
            this,
            "__setProp_team_2_score_progress_indicator_sprite_movies_4",
            &[],
        )?;
        u.send(
            u.get(this, "team1LastPlayers")?,
            "registerRenderer",
            &[u.class("WhiteDead")?],
        )?;
        u.send(
            u.get(this, "team2LastPlayers")?,
            "registerRenderer",
            &[u.class("RedDead")?],
        )?;
        u.set(u.get(this, "team_1_score")?, "visible", Flag(false))?;
        u.set(u.get(this, "team_2_score")?, "visible", Flag(false))?;
        u.set(u.get(this, "team1LastPlayers")?, "visible", Flag(false))?;
        u.set(u.get(this, "team2LastPlayers")?, "visible", Flag(false))?;
        u.set(u.get(this, "team1Progress")?, "visible", Flag(false))?;
        u.set(u.get(this, "team2Progress")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "__setPropDict",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(this, "__lastFrameProp", Number(-1.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(1.0),
                u.get(this, "frame2")?,
                Number(2.0),
                u.get(this, "frame3")?,
                Number(4.0),
                u.get(this, "frame5")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "FRAME_CONSTRUCTED")?,
                u.get(this, "__setProp_handler")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_minimap {
    use super::*;
    pub const SRV_MINIMAP: Panel = Panel {
        name: "SrvMinimap",
        base: "survarium.controls.Minimap",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.Minimap", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_oxygen_container {
    use super::*;
    pub const SRV_OXYGEN_CONTAINER: Panel = Panel {
        name: "SrvOxygenContainer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("progress_indicator", Kind::Reference),
            Field("textField_progreess", Kind::Reference),
            Method("set_oxygen", set_oxygen),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_oxygen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let percent = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let time = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        u.send(
            u.get(this, "progress_indicator")?,
            "set_progress",
            &[Number((u.number(percent)) / (100.0))],
        )?;
        let tm = Number((u.number(time)) / (1000.0));
        u.set(
            u.get(this, "textField_progreess")?,
            "text",
            u.send(u.send(tm, "toFixed", &[Number(1.0)])?, "toString", &[])?,
        )?;
        u.set(
            u.get(this, "textField_progreess")?,
            "x",
            Number(
                (u.number(u.plus(
                    u.path(this, &["progress_indicator", "x"])?,
                    u.path(this, &["progress_indicator", "progress_thumb", "width"])?,
                ))) - ((u.number(u.path(this, &["textField_progreess", "textWidth"])?)) / (2.0)),
            ),
        )?;
        Ok(Undefined)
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

pub mod srv_player_list {
    use super::*;
    pub const SRV_PLAYER_LIST: Panel = Panel {
        name: "SrvPlayerList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("minimap", Kind::Reference),
            Field("players", Kind::Reference),
            Field("_players", Kind::Reference),
            Field("playerUpdate", Kind::Reference),
            Method("addEv", add_ev),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn add_ev(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_players",
            u.list(&[
                u.record(&[
                    ("id", Number(1.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("1")),
                    ("ping", Number(50.0)),
                ]),
                u.record(&[
                    ("id", Number(2.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("2")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(3.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("3")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(4.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("4")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(5.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("5")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(6.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("6")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(7.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("7")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(8.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("8")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(9.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("9")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(10.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("10")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(11.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("11")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(12.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("12")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(13.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("13")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(14.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("14")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(15.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("15")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(16.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("16")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(17.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("17")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(18.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("18")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(19.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("19")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(20.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("20")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(21.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("21")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(22.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("22")),
                    ("ping", Number(116.0)),
                ]),
                u.record(&[
                    ("id", Number(23.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("23")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(24.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("24")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(25.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("25")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(26.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("26")),
                    ("ping", Number(18.0)),
                ]),
                u.record(&[
                    ("id", Number(27.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("27")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(28.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("28")),
                    ("ping", Number(116.0)),
                ]),
                u.record(&[
                    ("id", Number(29.0)),
                    ("team", Number(2.0)),
                    ("name", u.text("29")),
                    ("ping", Number(2000.0)),
                ]),
                u.record(&[
                    ("id", Number(30.0)),
                    ("team", Number(1.0)),
                    ("name", u.text("30")),
                    ("ping", Number(116.0)),
                ]),
            ]),
        )?;
        u.set(
            this,
            "playerUpdate",
            u.record(&[
                ("id", Number(14.0)),
                ("kills", Number(5.0)),
                ("deaths", Number(2.0)),
                ("ping", Number(23.0)),
                ("rating", Number(600.0)),
            ]),
        )?;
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

pub mod srv_quick_item_renderer {
    use super::*;
    pub const SRV_QUICK_ITEM_RENDERER: Panel = Panel {
        name: "SrvQuickItemRenderer",
        base: "survarium.controls.QuickItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame20", frame20),
            Method("frame21", frame21),
            Method("frame40", frame40),
            Method("frame41", frame41),
            Method("frame60", frame60),
            Method("frame61", frame61),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame21(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame41(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame61(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.QuickItemRenderer", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(20.0),
                u.get(this, "frame21")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(40.0),
                u.get(this, "frame41")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(60.0),
                u.get(this, "frame61")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_quick_slots {
    use super::*;
    pub const SRV_QUICK_SLOTS: Panel = Panel {
        name: "SrvQuickSlots",
        base: "survarium.controls.QuickSlots",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_slots_list_SrvQuickSlots_Layer1_0",
            __set_prop_slots_list_srv_quick_slots_layer1_0,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_slots_list_srv_quick_slots_layer1_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "slots_list")?,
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

        u.set(u.get(this, "slots_list")?, "columnWidth", Number(85.0))?;
        u.set(
            u.get(this, "slots_list")?,
            "direction",
            u.text("horizontal"),
        )?;
        u.set(u.get(this, "slots_list")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "slots_list")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "externalColumnCount",
            Number(0.0),
        )?;
        u.set(u.get(this, "slots_list")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "slots_list")?,
            "itemRendererName",
            u.text("SrvQuickItemRenderer"),
        )?;
        u.set(
            u.get(this, "slots_list")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "slots_list")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "slots_list")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(4.0)),
                ("right", Number(4.0)),
                ("bottom", Number(4.0)),
                ("left", Number(4.0)),
            ]),
        )?;
        u.set(u.get(this, "slots_list")?, "rowHeight", Number(64.0))?;
        u.set(u.get(this, "slots_list")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "slots_list")?, "visible", Flag(true))?;
        u.set(u.get(this, "slots_list")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "slots_list")?,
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
        u.base_init(this, "survarium.controls.QuickSlots", &[])?;
        u.send(this, "__setProp_slots_list_SrvQuickSlots_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub mod srv_qust_list_renderer {
    use super::*;
    pub const SRV_QUST_LIST_RENDERER: Panel = Panel {
        name: "SrvQustListRenderer",
        base: "survarium.quest.QuestListRenderHUD",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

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
        u.base_init(this, "survarium.quest.QuestListRenderHUD", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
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

pub const SRV_SECTION_INDICATOR: Panel = Panel {
    name: "SrvSectionIndicator",
    base: "survarium.controls.SectionIndicator",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_text_warning {
    use super::*;
    pub const SRV_TEXT_WARNING: Panel = Panel {
        name: "SrvTextWarning",
        base: "survarium.controls.mc_text_warning",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "contextText")?,
            "defaultTextFormat",
            u.send(u.get(this, "contextText")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.mc_text_warning", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_tile_list {
    use super::*;
    pub const SRV_TILE_LIST: Panel = Panel {
        name: "SrvTileList",
        base: "scaleform.clik.controls.TileList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.TileList", &[])?;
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
            ],
        )?;
        Ok(Undefined)
    }
}

pub const SRV_TUTORIAL_SLIDERS: Panel = Panel {
    name: "SrvTutorialSliders",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("background", Kind::Reference),
        Field("textField2", Kind::Reference),
        Field("textField3", Kind::Reference),
        Field("textField1", Kind::Reference),
        Field("textField4", Kind::Reference),
    ],
    start: None,
    create: None,
};

pub mod srv_warning_message {
    use super::*;
    pub const SRV_WARNING_MESSAGE: Panel = Panel {
        name: "SrvWarningMessage",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mc_text", Kind::Reference),
            Method("frame9", frame9),
            Method("frame17", frame17),
        ],
        start: None,
        create: Some(build),
    };

    fn frame9(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame17(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(8.0),
                u.get(this, "frame9")?,
                Number(16.0),
                u.get(this, "frame17")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const TASK_RENDERER: Panel = Panel {
    name: "TaskRenderer",
    base: "survarium.quest.TaskRendererHUD",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod text_input_skinned_chat_low {
    use super::*;
    pub const TEXT_INPUT_SKINNED_CHAT_LOW: Panel = Panel {
        name: "TextInputSkinnedChat_low",
        base: "scaleform.clik.controls.TextInput",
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
        u.base_init(this, "scaleform.clik.controls.TextInput", &[])?;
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
