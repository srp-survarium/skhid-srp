use super::*;

pub mod layout {
    use super::*;
    pub const LAYOUT: Panel = Panel {
        name: "scaleform.clik.layout.Layout",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("STAGE_ALIGN_CENTER", Kind::String)],
        instance: &[
            Field("identifier", Kind::String),
            Field("afterReflow", Kind::Reference),
            Field("beforeReflow", Kind::Reference),
            Field("_rect", Kind::Reference),
            Field("_tiedToStageSize", Kind::Boolean),
            Field("_tiedToParent", Kind::Boolean),
            Field("_hidden", Kind::Boolean),
            Field("_parent", Kind::Reference),
            Field("_managedSprites", Kind::Reference),
            Field("_aspectRatio", Kind::String),
            Field("_scaleFactor", Kind::Number),
            Method("initialize", initialize),
            Read("rect", get_rect),
            Write("rect", set_rect),
            Read("tiedToStageSize", get_tied_to_stage_size),
            Write("tiedToStageSize", set_tied_to_stage_size),
            Read("tiedToParent", get_tied_to_parent),
            Write("tiedToParent", set_tied_to_parent),
            Read("hidden", get_hidden),
            Write("hidden", set_hidden),
            Read("width", get_width),
            Write("width", set_width),
            Read("height", get_height),
            Write("height", set_height),
            Read("scaleX", get_scale_x),
            Write("scaleX", set_scale_x),
            Read("scaleY", get_scale_y),
            Write("scaleY", set_scale_y),
            Method("reflow", reflow),
            Method("reset", reset),
            Method("resortManagedSprites", resort_managed_sprites),
            Method("invalidate", invalidate),
            Method("handleStageInvalidation", handle_stage_invalidation),
            Method("handleAddedToStage", handle_added_to_stage),
            Method("configUI", config_ui),
            Method("handleFirstEnterFrame", handle_first_enter_frame),
            Method("analyzeSpritesOnStage", analyze_sprites_on_stage),
            Method("handleSpriteAddedToParent", handle_sprite_added_to_parent),
            Method(
                "handleSpriteRemovedFromParent",
                handle_sprite_removed_from_parent,
            ),
            Method("handleParentResize", handle_parent_resize),
            Method("handleStageResize", handle_stage_resize),
            Method("updateAspectRatio", update_aspect_ratio),
            Method("setScaleFactor", set_scale_factor),
            Method("evaluateLayoutForSprite", evaluate_layout_for_sprite),
            Method("insertIntoSortedVector", insert_into_sorted_vector),
            Method("calculateOffsets", calculate_offsets),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "handleAddedToStage")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            this,
            "_managedSprites",
            u.construct(u.class("Vector")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn get_rect(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_rect")
    }

    fn set_rect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_rect", value)?;
        Ok(Undefined)
    }

    fn get_tied_to_stage_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_tiedToStageSize")?)))
    }

    fn set_tied_to_stage_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_tiedToStageSize")?) {
            return Ok(Undefined);
        }
        u.set(this, "_tiedToStageSize", value)?;
        u.set(this, "_tiedToParent", Flag(false))?;
        if !u.get(this, "stage")?.missing() {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "RESIZE")?,
                    u.get(this, "handleStageResize")?,
                    Flag(false),
                ],
            )?;
            if u.truth(u.get(this, "_tiedToStageSize")?) {
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "RESIZE")?,
                        u.get(this, "handleStageResize")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(this, "updateAspectRatio", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn get_tied_to_parent(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_tiedToParent")?)))
    }

    fn set_tied_to_parent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_tiedToParent")?) {
            return Ok(Undefined);
        }
        u.set(this, "_tiedToParent", value)?;
        u.set(this, "_tiedToStageSize", Flag(false))?;
        if !u.get(this, "_parent")?.missing() {
            u.send(
                u.get(this, "_parent")?,
                "removeEventListener",
                &[
                    u.text("resize"),
                    u.get(this, "handleParentResize")?,
                    Flag(false),
                ],
            )?;
            if u.truth(u.get(this, "_tiedToParent")?) {
                u.send(
                    u.get(this, "_parent")?,
                    "addEventListener",
                    &[
                        u.text("resize"),
                        u.get(this, "handleParentResize")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn get_hidden(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_hidden")?)))
    }

    fn set_hidden(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_hidden", value)?;
        u.set(this, "visible", Flag(!(u.truth(u.get(this, "_hidden")?))))?;
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "Sprite", "width")?)))
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "width", value)?;
        if u.compare(value, Number(0.0), Comparison::Greater) {
            u.send(this, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "Sprite", "height")?)))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "height", value)?;
        if u.compare(value, Number(0.0), Comparison::Greater) {
            u.send(this, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn get_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "Sprite", "scaleX")?)))
    }

    fn set_scale_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "scaleX", value)?;
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn get_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "Sprite", "scaleY")?)))
    }

    fn set_scale_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "scaleY", value)?;
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn reflow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_tm2: Value;
        let mut spr: Value;
        let mut ld: Value;
        let mut align_h: Value;
        let mut align_v: Value;
        let mut offset_h: Value;
        let mut offset_v: Value;
        let mut relative_h: Value;
        let mut rel_h_object: Value;
        let mut relative_v: Value;
        let mut rel_v_object: Value;
        let v_tm: Value;
        if u.is(u.get(this, "beforeReflow")?, u.class("Function")?) {
            v_tm2 = u.get(this, "beforeReflow")?;
            u.set(this, "beforeReflow", Null)?;
            u.call(v_tm2, &[])?;
        }
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_managedSprites", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            spr = u.at(u.get(this, "_managedSprites")?, i)?;
            ld = u.cast(
                u.at(spr, u.text("layoutData"))?,
                u.class("scaleform.clik.layout.LayoutData")?,
            );
            align_h = u.coerce(u.get(ld, "alignH")?, Kind::String);
            align_v = u.coerce(u.get(ld, "alignV")?, Kind::String);
            offset_h = Number(
                u.number(
                    if (u.truth(u.get(this, "_tiedToStageSize")?))
                        && (!u
                            .at(u.get(ld, "offsetHashH")?, u.get(this, "_aspectRatio")?)?
                            .missing())
                    {
                        u.at(u.get(ld, "offsetHashH")?, u.get(this, "_aspectRatio")?)?
                    } else {
                        u.get(ld, "offsetH")?
                    },
                ),
            );
            offset_v = Number(
                u.number(
                    if (u.truth(u.get(this, "_tiedToStageSize")?))
                        && (!u
                            .at(u.get(ld, "offsetHashV")?, u.get(this, "_aspectRatio")?)?
                            .missing())
                    {
                        u.at(u.get(ld, "offsetHashV")?, u.get(this, "_aspectRatio")?)?
                    } else {
                        u.get(ld, "offsetV")?
                    },
                ),
            );
            relative_h = u.coerce(u.get(ld, "relativeToH")?, Kind::String);
            rel_h_object = if !relative_h.missing() {
                u.cast(
                    u.send(u.get(this, "_parent")?, "getChildByName", &[relative_h])?,
                    u.class("Sprite")?,
                )
            } else {
                Null
            };
            relative_v = u.coerce(u.get(ld, "relativeToV")?, Kind::String);
            rel_v_object = if !relative_v.missing() {
                u.cast(
                    u.send(u.get(this, "_parent")?, "getChildByName", &[relative_v])?,
                    u.class("Sprite")?,
                )
            } else {
                Null
            };
            if !u.equals(align_h, u.text("none")) {
                if u.equals(align_h, u.text("left")) {
                    if rel_h_object.missing() {
                        u.set(spr, "x", u.plus(u.path(this, &["rect", "x"])?, offset_h))?;
                    } else {
                        u.set(
                            spr,
                            "x",
                            u.plus(
                                Number(
                                    (u.number(u.get(rel_h_object, "x")?))
                                        - (u.number(u.get(spr, "width")?)),
                                ),
                                offset_h,
                            ),
                        )?;
                    }
                } else if u.equals(align_h, u.text("right")) {
                    if rel_h_object.missing() {
                        u.set(
                            spr,
                            "x",
                            u.plus(
                                Number(
                                    (u.number(u.path(this, &["rect", "width"])?))
                                        - (u.number(u.get(spr, "width")?)),
                                ),
                                offset_h,
                            ),
                        )?;
                        if (u.truth(u.get(this, "_tiedToStageSize")?))
                            && (((u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(
                                    u.class("scaleform.clik.layout.Layout")?,
                                    "STAGE_ALIGN_CENTER",
                                )?,
                            )) || (u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(u.class("StageAlign")?, "TOP")?,
                            ))) || (u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(u.class("StageAlign")?, "BOTTOM")?,
                            )))
                        {
                            {
                                let target_obj = spr;
                                u.set(
                                    target_obj,
                                    "x",
                                    u.plus(u.get(target_obj, "x")?, u.path(this, &["rect", "x"])?),
                                )?
                            };
                        }
                    } else {
                        u.set(
                            spr,
                            "x",
                            u.add(&[
                                u.get(rel_h_object, "x")?,
                                u.get(rel_h_object, "width")?,
                                offset_h,
                            ]),
                        )?;
                    }
                } else if u.equals(align_h, u.text("center")) {
                    u.set(
                        spr,
                        "x",
                        u.plus(
                            Number(
                                (((u.number(u.path(this, &["rect", "width"])?))
                                    - (u.number(u.path(this, &["rect", "x"])?)))
                                    / (2.0))
                                    - ((u.number(u.get(spr, "width")?)) / (2.0)),
                            ),
                            offset_h,
                        ),
                    )?;
                }
            }
            if !u.equals(align_v, u.text("none")) {
                if u.equals(align_v, u.text("top")) {
                    if rel_v_object.missing() {
                        u.set(spr, "y", u.plus(u.path(this, &["rect", "y"])?, offset_v))?;
                    } else {
                        u.set(
                            spr,
                            "y",
                            u.plus(
                                Number(
                                    (u.number(u.get(rel_v_object, "y")?))
                                        - (u.number(u.get(spr, "height")?)),
                                ),
                                offset_v,
                            ),
                        )?;
                    }
                } else if u.equals(align_v, u.text("bottom")) {
                    if rel_v_object.missing() {
                        u.set(
                            spr,
                            "y",
                            u.plus(
                                Number(
                                    (u.number(u.path(this, &["rect", "height"])?))
                                        - (u.number(u.get(spr, "height")?)),
                                ),
                                offset_v,
                            ),
                        )?;
                        if (u.truth(u.get(this, "_tiedToStageSize")?))
                            && (((u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(
                                    u.class("scaleform.clik.layout.Layout")?,
                                    "STAGE_ALIGN_CENTER",
                                )?,
                            )) || (u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(u.class("StageAlign")?, "TOP")?,
                            ))) || (u.equals(
                                u.path(this, &["stage", "align"])?,
                                u.get(u.class("StageAlign")?, "BOTTOM")?,
                            )))
                        {
                            {
                                let target_obj = spr;
                                u.set(
                                    target_obj,
                                    "y",
                                    u.plus(u.get(target_obj, "y")?, u.path(this, &["rect", "y"])?),
                                )?
                            };
                        }
                    } else {
                        u.set(
                            spr,
                            "y",
                            u.add(&[
                                u.get(rel_v_object, "y")?,
                                u.get(rel_v_object, "height")?,
                                offset_v,
                            ]),
                        )?;
                    }
                } else if u.equals(align_v, u.text("center")) {
                    u.set(
                        spr,
                        "y",
                        u.plus(
                            Number(
                                (((u.number(u.path(this, &["rect", "height"])?))
                                    - (u.number(u.path(this, &["rect", "y"])?)))
                                    / (2.0))
                                    - ((u.number(u.get(spr, "height")?)) / (2.0)),
                            ),
                            offset_v,
                        ),
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.is(u.get(this, "afterReflow")?, u.class("Function")?) {
            v_tm = u.get(this, "afterReflow")?;
            u.set(this, "afterReflow", Null)?;
            u.call(v_tm, &[])?;
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "stage")?.missing() {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_managedSprites",
            u.construct(u.class("Vector")?, &[])?,
        )?;
        u.send(this, "configUI", &[])?;
        Ok(Undefined)
    }

    fn resort_managed_sprites(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = u.construct(u.class("Vector")?, &[])?;

        while u.compare(
            u.path(this, &["_managedSprites", "length"])?,
            Number(1.0),
            Comparison::GreaterEqual,
        ) {
            u.iteration()?;
            u.send(
                this,
                "insertIntoSortedVector",
                &[u.send(u.get(this, "_managedSprites")?, "pop", &[])?, list],
            )?;
        }
        u.set(this, "_managedSprites", list)?;
        Ok(Undefined)
    }

    fn invalidate(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "handleStageInvalidation")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "stage")?) {
            u.send(u.get(this, "stage")?, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_stage_invalidation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "handleStageInvalidation")?,
                Flag(false),
            ],
        )?;
        u.set(u.get(this, "_rect")?, "x", u.get(this, "x")?)?;
        u.set(u.get(this, "_rect")?, "y", u.get(this, "y")?)?;
        u.set(u.get(this, "_rect")?, "width", u.get(this, "width")?)?;
        u.set(u.get(this, "_rect")?, "height", u.get(this, "height")?)?;
        u.send(this, "reflow", &[])?;
        Ok(Undefined)
    }

    fn handle_added_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "configUI", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "handleAddedToStage")?,
                Flag(false),
            ],
        )?;
        u.set(
            this,
            "_parent",
            u.cast(u.get(this, "parent")?, u.class("MovieClip")?),
        )?;
        u.set(this, "visible", Flag(!(u.truth(u.get(this, "_hidden")?))))?;
        if (u.compare(u.get(this, "width")?, Number(0.0), Comparison::Greater))
            && (u.compare(u.get(this, "height")?, Number(0.0), Comparison::Greater))
        {
            u.set(
                this,
                "_rect",
                u.construct(
                    u.class("Rectangle")?,
                    &[
                        u.get(this, "x")?,
                        u.get(this, "y")?,
                        u.get(this, "width")?,
                        u.get(this, "height")?,
                    ],
                )?,
            )?;
        }
        if u.get(this, "_rect")?.missing() {
            if u.truth(u.get(this, "_tiedToStageSize")?) {
                u.set(
                    this,
                    "_rect",
                    if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "enabled")?) {
                        u.get(u.class("scaleform.gfx.Extensions")?, "visibleRect")?
                    } else {
                        u.construct(
                            u.class("Rectangle")?,
                            &[
                                Number(0.0),
                                Number(0.0),
                                u.path(this, &["stage", "stageWidth"])?,
                                u.path(this, &["stage", "stageHeight"])?,
                            ],
                        )?
                    },
                )?;
            } else {
                u.set(
                    this,
                    "_rect",
                    u.construct(
                        u.class("Rectangle")?,
                        &[
                            Number(0.0),
                            Number(0.0),
                            u.path(this, &["_parent", "width"])?,
                            u.path(this, &["_parent", "height"])?,
                        ],
                    )?,
                )?;
                u.set(this, "_tiedToParent", Flag(true))?;
            }
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "handleFirstEnterFrame")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_parent")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "handleSpriteAddedToParent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_parent")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleSpriteRemovedFromParent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "_tiedToStageSize")?) {
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RESIZE")?,
                    u.get(this, "handleStageResize")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else if u.truth(u.get(this, "_tiedToParent")?) {
            u.send(
                u.get(this, "_parent")?,
                "addEventListener",
                &[
                    u.text("resize"),
                    u.get(this, "handleParentResize")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_first_enter_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "handleFirstEnterFrame")?,
                Flag(false),
            ],
        )?;
        u.send(this, "analyzeSpritesOnStage", &[])?;
        Ok(Undefined)
    }

    fn analyze_sprites_on_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut spr: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_parent", "numChildren"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            spr = u.cast(
                u.send(u.get(this, "_parent")?, "getChildAt", &[i])?,
                u.class("Sprite")?,
            );
            if !u.equals(spr, this) {
                u.send(this, "evaluateLayoutForSprite", &[spr])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "reflow", &[])?;
        Ok(Undefined)
    }

    fn handle_sprite_added_to_parent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let spr = u.cast(u.get(e, "target")?, u.class("Sprite")?);
        if !u.equals(u.get(spr, "parent")?, u.get(this, "_parent")?) {
            return Ok(Undefined);
        }
        u.send(this, "evaluateLayoutForSprite", &[spr])?;
        u.send(this, "reflow", &[])?;
        Ok(Undefined)
    }

    fn handle_sprite_removed_from_parent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let spr = u.cast(u.get(e, "target")?, u.class("Sprite")?);
        if !u.equals(u.get(spr, "parent")?, u.get(this, "_parent")?) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_managedSprites", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(u.at(u.get(this, "_managedSprites")?, i)?, spr) {
                u.send(u.get(this, "_managedSprites")?, "splice", &[i, Number(1.0)])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_parent_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_rect")?,
            "width",
            u.path(this, &["_parent", "width"])?,
        )?;
        u.set(
            u.get(this, "_rect")?,
            "height",
            u.path(this, &["_parent", "height"])?,
        )?;
        u.send(this, "reflow", &[])?;
        Ok(Undefined)
    }

    fn handle_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateAspectRatio", &[])?;
        u.send(this, "reflow", &[])?;
        Ok(Undefined)
    }

    fn update_aspect_ratio(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ar: Value;
        if (u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "enabled")?))
            && (u.equals(u.get(this, "_scaleFactor")?, Number(1.0)))
        {
            u.set(
                this,
                "_rect",
                u.get(u.class("scaleform.gfx.Extensions")?, "visibleRect")?,
            )?;
            ar = Number(
                (u.number(u.path(this, &["rect", "width"])?))
                    / (u.number(u.path(this, &["rect", "height"])?)),
            );
            'choice1: {
                let case_value = ar;
                let choice = if case_value == Number((4.0) / (3.0)) {
                    0
                } else if case_value == Number((16.0) / (9.0)) {
                    1
                } else if case_value == Number((16.0) / (10.0)) {
                    2
                } else {
                    3
                };
                if choice == 0 {
                    u.set(this, "_aspectRatio", u.text("4:3"))?;
                    break 'choice1;
                }
                if choice <= 1 {
                    u.set(this, "_aspectRatio", u.text("16:9"))?;
                    break 'choice1;
                }
                if choice <= 2 {
                    u.set(this, "_aspectRatio", u.text("16:10"))?;
                    break 'choice1;
                }
                if choice <= 3 {
                    break 'choice1;
                }
            }
        } else {
            u.set(
                u.get(this, "_rect")?,
                "width",
                Number(
                    (u.number(u.path(this, &["stage", "stageWidth"])?))
                        / (u.number(u.get(this, "_scaleFactor")?)),
                ),
            )?;
            u.set(
                u.get(this, "_rect")?,
                "height",
                Number(
                    (u.number(u.path(this, &["stage", "stageHeight"])?))
                        / (u.number(u.get(this, "_scaleFactor")?)),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn set_scale_factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_scaleFactor", value)?;
        u.send(this, "handleStageResize", &[Null])?;
        Ok(Undefined)
    }

    fn evaluate_layout_for_sprite(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let spr = Value::arg(args, 0);

        if spr.missing() {
            return Ok(Undefined);
        }

        let l_data = u.at(spr, u.text("layoutData"))?;
        if (!l_data.missing())
            && ((u.get(l_data, "layoutIdentifier")?.missing())
                || (u.equals(
                    u.get(l_data, "layoutIdentifier")?,
                    u.get(this, "identifier")?,
                )))
        {
            u.send(
                this,
                "insertIntoSortedVector",
                &[spr, u.get(this, "_managedSprites")?],
            )?;
            u.send(this, "calculateOffsets", &[spr])?;
        }
        Ok(Undefined)
    }

    fn insert_into_sorted_vector(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let spr = Value::arg(args, 0);
        let list = Value::arg(args, 1);

        let mut inserted: Value;
        let mut i: Value;
        let mut ld: Value;
        let l_index = Number(f64::from(u.int(u.get(
            u.cast(
                u.at(spr, u.text("layoutData"))?,
                u.class("scaleform.clik.layout.LayoutData")?,
            ),
            "layoutIndex",
        )?)));
        if (u.equals(u.get(list, "length")?, Number(0.0))) || (u.equals(l_index, Number(-1.0))) {
            u.send(list, "push", &[spr])?;
        } else {
            inserted = Flag(false);
            i = Number(0.0);

            while (u.compare(i, u.get(list, "length")?, Comparison::Less)) && (!(u.truth(inserted)))
            {
                u.iteration()?;
                ld = u.cast(
                    u.at(u.at(list, i)?, u.text("layoutData"))?,
                    u.class("scaleform.clik.layout.LayoutData")?,
                );
                if (u.compare(l_index, Number(0.0), Comparison::GreaterEqual))
                    && (u.compare(l_index, u.get(ld, "layoutIndex")?, Comparison::LessEqual))
                {
                    u.send(list, "splice", &[i, Number(0.0), spr])?;
                    inserted = Flag(true);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            if !(u.truth(inserted)) {
                u.send(list, "push", &[spr])?;
            }
        }
        Ok(Undefined)
    }

    fn calculate_offsets(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let spr = Value::arg(args, 0);

        let ld = u.cast(
            u.at(spr, u.text("layoutData"))?,
            u.class("scaleform.clik.layout.LayoutData")?,
        );
        let align_h = u.coerce(u.get(ld, "alignH")?, Kind::String);
        let align_v = u.coerce(u.get(ld, "alignV")?, Kind::String);
        let relative_h = u.coerce(u.get(ld, "relativeToH")?, Kind::String);
        let rel_h_object = if !relative_h.missing() {
            u.cast(
                u.send(u.get(this, "_parent")?, "getChildByName", &[relative_h])?,
                u.class("Sprite")?,
            )
        } else {
            Null
        };
        let relative_v = u.coerce(u.get(ld, "relativeToV")?, Kind::String);
        let rel_v_object = if !relative_v.missing() {
            u.cast(
                u.send(u.get(this, "_parent")?, "getChildByName", &[relative_v])?,
                u.class("Sprite")?,
            )
        } else {
            Null
        };
        if u.equals(u.get(ld, "offsetH")?, Number(-1.0)) && !u.equals(align_h, u.text("none")) {
            if u.equals(align_h, u.text("left")) {
                if rel_h_object.missing() {
                    u.set(
                        ld,
                        "offsetH",
                        Number(
                            (u.number(u.get(spr, "x")?))
                                - (u.number(u.path(this, &["rect", "x"])?)),
                        ),
                    )?;
                } else {
                    u.set(
                        ld,
                        "offsetH",
                        Number(
                            (u.number(u.get(spr, "x")?))
                                - (u.number(u.plus(
                                    u.get(rel_h_object, "x")?,
                                    u.get(rel_h_object, "width")?,
                                ))),
                        ),
                    )?;
                }
            } else if u.equals(align_h, u.text("right")) {
                if rel_h_object.missing() {
                    u.set(
                        ld,
                        "offsetH",
                        Number(
                            (u.number(u.plus(u.get(spr, "x")?, u.get(spr, "width")?)))
                                - (u.number(u.path(this, &["rect", "width"])?)),
                        ),
                    )?;
                } else {
                    u.set(
                        ld,
                        "offsetH",
                        Number(
                            (u.number(u.get(spr, "x")?)) - (u.number(u.get(rel_h_object, "x")?)),
                        ),
                    )?;
                }
            }
        }
        if u.equals(u.get(ld, "offsetV")?, Number(-1.0)) && !u.equals(align_v, u.text("none")) {
            if u.equals(align_v, u.text("top")) {
                if rel_v_object.missing() {
                    u.set(
                        ld,
                        "offsetV",
                        Number(
                            (u.number(u.get(spr, "y")?))
                                - (u.number(u.path(this, &["rect", "y"])?)),
                        ),
                    )?;
                } else {
                    u.set(
                        ld,
                        "offsetV",
                        Number(
                            (u.number(u.get(spr, "y")?))
                                - (u.number(u.plus(
                                    u.get(rel_v_object, "y")?,
                                    u.get(rel_v_object, "height")?,
                                ))),
                        ),
                    )?;
                }
            } else if u.equals(align_v, u.text("bottom")) {
                if rel_v_object.missing() {
                    u.set(
                        ld,
                        "offsetV",
                        Number(
                            (u.number(u.plus(u.get(spr, "y")?, u.get(spr, "height")?)))
                                - (u.number(u.path(this, &["rect", "height"])?)),
                        ),
                    )?;
                } else {
                    u.set(
                        ld,
                        "offsetV",
                        Number(
                            (u.number(u.get(spr, "y")?)) - (u.number(u.get(rel_v_object, "y")?)),
                        ),
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "STAGE_ALIGN_CENTER", u.text(""))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_aspectRatio", u.text(""))?;
        u.set(this, "_scaleFactor", Number(1.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.send(this, "initialize", &[])?;
        Ok(Undefined)
    }
}

pub mod layout_data {
    use super::*;
    pub const LAYOUT_DATA: Panel = Panel {
        name: "scaleform.clik.layout.LayoutData",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ASPECT_RATIO_4_3", Kind::String),
            Field("ASPECT_RATIO_16_9", Kind::String),
            Field("ASPECT_RATIO_16_10", Kind::String),
        ],
        instance: &[
            Field("alignH", Kind::String),
            Field("alignV", Kind::String),
            Field("offsetH", Kind::Int),
            Field("offsetV", Kind::Int),
            Field("offsetHashH", Kind::Reference),
            Field("offsetHashV", Kind::Reference),
            Field("relativeToH", Kind::String),
            Field("relativeToV", Kind::String),
            Field("layoutIndex", Kind::Int),
            Field("layoutIdentifier", Kind::String),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[LayoutData, h: "),
                u.get(this, "alignH")?,
                u.text(", v: "),
                u.get(this, "alignV")?,
                u.text(", oh: "),
                u.get(this, "offsetH")?,
                u.text(", ov: "),
                u.get(this, "offsetV")?,
                u.text(", relh: "),
                u.get(this, "relativeToH")?,
                u.text(", relv: "),
                u.get(this, "relativeToV")?,
                u.text(", idx: "),
                u.get(this, "layoutIndex")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ASPECT_RATIO_4_3", u.text("4:3"))?;
        u.set(this, "ASPECT_RATIO_16_9", u.text("16:9"))?;
        u.set(this, "ASPECT_RATIO_16_10", u.text("16:10"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_align_h = u.coerce(
            args.first().copied().unwrap_or(u.text("none")),
            Kind::String,
        );
        let v_align_v = u.coerce(args.get(1).copied().unwrap_or(u.text("none")), Kind::String);
        let v_offset_h = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(-1.0))),
        ));
        let v_offset_v = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(-1.0))),
        ));
        let v_relative_to_h = u.coerce(args.get(4).copied().unwrap_or(Null), Kind::String);
        let v_relative_to_v = u.coerce(args.get(5).copied().unwrap_or(Null), Kind::String);
        let v_layout_index = Number(f64::from(
            u.int(args.get(6).copied().unwrap_or(Number(-1.0))),
        ));
        let v_layout_identifer = u.coerce(args.get(7).copied().unwrap_or(Null), Kind::String);
        u.set(this, "offsetH", Number(-1.0))?;
        u.set(this, "offsetV", Number(-1.0))?;
        u.set(this, "layoutIndex", Number(-1.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "alignH", v_align_h)?;
        u.set(this, "alignV", v_align_v)?;
        u.set(this, "offsetH", v_offset_h)?;
        u.set(this, "offsetV", v_offset_v)?;
        u.set(this, "relativeToH", v_relative_to_h)?;
        u.set(this, "relativeToV", v_relative_to_v)?;
        u.set(this, "layoutIndex", v_layout_index)?;
        u.set(this, "layoutIdentifier", v_layout_identifer)?;
        u.set(
            this,
            "offsetHashH",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(
            this,
            "offsetHashV",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}
