use super::*;

pub mod asdasfa_66 {
    use super::*;
    pub const ASDASFA_66: Panel = Panel {
        name: "fpsHUD_fla.asdasfa_66",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1), Method("frame11", frame11)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame11(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "gotoAndStop", &[Number(1.0)])?;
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
                Number(10.0),
                u.get(this, "frame11")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod bars_container_130 {
    use super::*;
    pub const BARS_CONTAINER_130: Panel = Panel {
        name: "fpsHUD_fla.bars_container_130",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("barsContainer", Kind::Reference),
            Method("frame20", frame20),
        ],
        start: None,
        create: Some(build),
    };

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "COMPLETE")?])?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(19.0), u.get(this, "frame20")?],
        )?;
        Ok(Undefined)
    }
}

pub mod bleed_116 {
    use super::*;
    pub const BLEED_116: Panel = Panel {
        name: "fpsHUD_fla.bleed_116",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("pain_indicator", Kind::Reference),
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

pub mod bool_ter_ster_173 {
    use super::*;
    pub const BOOL_TER_STER_173: Panel = Panel {
        name: "fpsHUD_fla.boolTerSter_173",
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

pub mod crosshair_mc_128 {
    use super::*;
    pub const CROSSHAIR_MC_128: Panel = Panel {
        name: "fpsHUD_fla.crosshair_mc_128",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame500", frame500)],
        start: None,
        create: Some(build),
    };

    fn frame500(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(499.0), u.get(this, "frame500")?],
        )?;
        Ok(Undefined)
    }
}

pub mod damage_cross_hair_132 {
    use super::*;
    pub const DAMAGE_CROSS_HAIR_132: Panel = Panel {
        name: "fpsHUD_fla.DamageCrossHair_132",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("part_1", Kind::Reference),
            Field("part_2", Kind::Reference),
            Field("part_3", Kind::Reference),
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

pub mod found_items_background_74 {
    use super::*;
    pub const FOUND_ITEMS_BACKGROUND_74: Panel = Panel {
        name: "fpsHUD_fla.found_items_background_74",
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

pub mod mc_artifacts_progress_control_41 {
    use super::*;
    pub const MC_ARTIFACTS_PROGRESS_CONTROL_41: Panel = Panel {
        name: "fpsHUD_fla.mc_artifacts_progress_control_41",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("slots", Kind::Reference),
            Field("team", Kind::Uint),
            Field("renderer_width", Kind::Uint),
            Method("set_progress", set_progress),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let max = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut art: Value;
        let mut i = Number(0.0);
        while u.compare(i, max, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "slots")?, i)?)) {
                art = u.construct(u.class("ArtifactMC")?, &[])?;
                u.set(
                    art,
                    "x",
                    Number((u.number(i)) * (u.number(u.get(this, "renderer_width")?))),
                )?;
                u.put(u.get(this, "slots")?, i, art)?;
                u.send(this, "addChild", &[art])?;
                u.send(art, "gotoAndStop", &[Number(1.0)])?;
                u.set(art, "scaleX", u.get(this, "scaleX")?)?;
            } else {
                art = u.at(u.get(this, "slots")?, i)?;
            }
            if u.equals(u.get(this, "team")?, Number(0.0)) {
                if u.compare(i, value, Comparison::Less) {
                    u.send(art, "gotoAndStop", &[Number(2.0)])?;
                } else if u.equals(u.get(art, "currentFrame")?, Number(2.0)) {
                    u.send(art, "gotoAndStop", &[Number(1.0)])?;
                }
            } else if u.compare(
                Number(((u.number(max)) - (u.number(i))) - (1.0)),
                value,
                Comparison::Less,
            ) {
                u.send(art, "gotoAndStop", &[Number(3.0)])?;
            } else if u.equals(u.get(art, "currentFrame")?, Number(3.0)) {
                u.send(art, "gotoAndStop", &[Number(1.0)])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        i = Number(f64::from(u.int(max) as u32));
        while u.compare(i, u.path(this, &["slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            art = u.at(u.get(this, "slots")?, Number((u.number(i)) - (1.0)))?;
            if u.truth(art) {
                u.send(this, "removeChild", &[art])?;
            }
            u.remove(u.get(this, "slots")?, Number((u.number(i)) - (1.0)))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(
            this,
            "x",
            Number((-((u.number(max)) * (u.number(u.get(this, "renderer_width")?)))) / (2.0)),
        )?;
        u.set(
            u.at(u.get(this, "parent")?, u.text("team_1_progress"))?,
            "x",
            Number((u.number(u.get(this, "x")?)) - (20.0)),
        )?;
        u.set(
            u.at(u.get(this, "parent")?, u.text("team_2_progress"))?,
            "x",
            u.add(&[u.get(this, "x")?, u.get(this, "width")?, Number(14.0)]),
        )?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "slots", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "team", Number(0.0))?;
        u.set(this, "renderer_width", Number(20.0))?;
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

pub mod mc_text_message_60 {
    use super::*;
    pub const MC_TEXT_MESSAGE_60: Panel = Panel {
        name: "fpsHUD_fla.mc_text_message_60",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("contextText", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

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

pub mod progress_oxygen_188 {
    use super::*;
    pub const PROGRESS_OXYGEN_188: Panel = Panel {
        name: "fpsHUD_fla.progress_oxygen_188",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("glow_thumb", Kind::Reference),
            Field("progress_thumb", Kind::Reference),
            Field("_progress", Kind::Number),
            Method("set_progress", set_progress),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "_progress")?, value) {
            return Ok(Undefined);
        }
        if u.compare(value, u.get(this, "_progress")?, Comparison::Less) {
            u.send(u.get(this, "glow_thumb")?, "gotoAndPlay", &[Number(2.0)])?;
        }
        u.set(this, "_progress", value)?;
        u.set(
            u.get(this, "progress_thumb")?,
            "width",
            Number((u.number(u.path(this, &["background", "width"])?)) * (u.number(value))),
        )?;
        u.set(
            u.get(this, "glow_thumb")?,
            "x",
            u.path(this, &["progress_thumb", "width"])?,
        )?;
        u.send(u.get(this, "glow_thumb")?, "gotoAndPlay", &[Number(2.0)])?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "glow_thumb")?, "gotoAndStop", &[Number(1.0)])?;
        u.set(this, "_progress", Number(-1.0))?;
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

pub mod progress_stamina2_110 {
    use super::*;
    pub const PROGRESS_STAMINA2_110: Panel = Panel {
        name: "fpsHUD_fla.progress_stamina2_110",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("glow_thumb", Kind::Reference),
            Field("progress_thumb", Kind::Reference),
            Field("_progress", Kind::Number),
            Method("set_progress", set_progress),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "_progress")?, value) {
            return Ok(Undefined);
        }
        if u.compare(value, u.get(this, "_progress")?, Comparison::Less) {
            u.send(u.get(this, "glow_thumb")?, "gotoAndPlay", &[Number(2.0)])?;
        }
        u.set(this, "_progress", value)?;
        u.set(
            u.get(this, "progress_thumb")?,
            "width",
            Number((u.number(u.path(this, &["background", "width"])?)) * (u.number(value))),
        )?;
        u.set(
            u.get(this, "glow_thumb")?,
            "x",
            u.path(this, &["progress_thumb", "width"])?,
        )?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "glow_thumb")?, "gotoAndStop", &[Number(1.0)])?;
        u.set(this, "_progress", Number(-1.0))?;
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

pub mod radial_wipe_72 {
    use super::*;
    pub const RADIAL_WIPE_72: Panel = Panel {
        name: "fpsHUD_fla.radialWipe_72",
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

pub mod radiation_120 {
    use super::*;
    pub const RADIATION_120: Panel = Panel {
        name: "fpsHUD_fla.radiation_120",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("infection_indicator", Kind::Reference),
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

pub mod sprite_anchor_6 {
    use super::*;
    pub const SPRITE_ANCHOR_6: Panel = Panel {
        name: "fpsHUD_fla.spriteAnchor_6",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("container", Kind::Reference),
            Method("frame10", frame10),
            Method("frame20", frame20),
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
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sync_show_container_174 {
    use super::*;
    pub const SYNC_SHOW_CONTAINER_174: Panel = Panel {
        name: "fpsHUD_fla.syncShowContainer_174",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("arrowsContainer", Kind::Reference),
            Method("frame58", frame58),
        ],
        start: None,
        create: Some(build),
    };

    fn frame58(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "gotoAndStop", &[Number(1.0)])?;
        u.send(
            u.get(this, "arrowsContainer")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(57.0), u.get(this, "frame58")?],
        )?;
        Ok(Undefined)
    }
}

pub mod thumb_progerss_113 {
    use super::*;
    pub const THUMB_PROGERSS_113: Panel = Panel {
        name: "fpsHUD_fla.thumb_progerss_113",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1), Method("frame40", frame40)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "gotoAndStop", &[Number(1.0)])?;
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
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod toxic_118 {
    use super::*;
    pub const TOXIC_118: Panel = Panel {
        name: "fpsHUD_fla.toxic_118",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("infection_indicator", Kind::Reference),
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
