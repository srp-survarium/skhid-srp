use super::*;

pub mod bitmap_asset {
    use super::*;
    pub const BITMAP_ASSET: Panel = Panel {
        name: "mx.core.BitmapAsset",
        base: "mx.core.FlexBitmap",
        interfaces: &[
            "mx.core.IFlexAsset",
            "mx.core.IFlexDisplayObject",
            "mx.core.ILayoutDirectionElement",
        ],
        shared: &[
            Field("VERSION", Kind::String),
            Field("FlexVersionClass", Kind::Reference),
            Field("MatrixUtilClass", Kind::Reference),
        ],
        instance: &[
            Field("layoutFeaturesClass", Kind::Reference),
            Field("layoutFeatures", Kind::Reference),
            Field("_height", Kind::Number),
            Field("_layoutDirection", Kind::String),
            Read("x", get_x),
            Write("x", set_x),
            Read("y", get_y),
            Write("y", set_y),
            Read("z", get_z),
            Write("z", set_z),
            Read("width", get_width),
            Write("width", set_width),
            Read("height", get_height),
            Write("height", set_height),
            Read("rotationX", get_rotation_x),
            Write("rotationX", set_rotation_x),
            Read("rotationY", get_rotation_y),
            Write("rotationY", set_rotation_y),
            Read("rotationZ", get_rotation_z),
            Write("rotationZ", set_rotation_z),
            Read("rotation", get_rotation),
            Write("rotation", set_rotation),
            Read("scaleX", get_scale_x),
            Write("scaleX", set_scale_x),
            Read("scaleY", get_scale_y),
            Write("scaleY", set_scale_y),
            Read("scaleZ", get_scale_z),
            Write("scaleZ", set_scale_z),
            Read("layoutDirection", get_layout_direction),
            Write("layoutDirection", set_layout_direction),
            Read("measuredHeight", get_measured_height),
            Read("measuredWidth", get_measured_width),
            Method("invalidateLayoutDirection", invalidate_layout_direction),
            Method("move", move_),
            Method("setActualSize", set_actual_size),
            Method("addedHandler", added_handler),
            Method("initAdvancedLayoutFeatures", init_advanced_layout_features),
            Method("validateTransformMatrix", validate_transform_matrix),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "x")?
            } else {
                u.path(this, &["layoutFeatures", "layoutX"])?
            },
        )))
    }

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "x")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "x", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutX", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "y")?
            } else {
                u.path(this, &["layoutFeatures", "layoutY"])?
            },
        )))
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "y")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "y", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutY", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_z(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "z")?
            } else {
                u.path(this, &["layoutFeatures", "layoutZ"])?
            },
        )))
    }

    fn set_z(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "z")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "z", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutZ", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut p = Null;
        if u.get(this, "layoutFeatures")?.missing() {
            return Ok(Number(u.number(u.base_get(
                this,
                "mx.core.FlexBitmap",
                "width",
            )?)));
        }
        if !u
            .get(u.class("mx.core.BitmapAsset")?, "MatrixUtilClass")?
            .missing()
        {
            p = u.call(
                u.at(
                    u.get(u.class("mx.core.BitmapAsset")?, "MatrixUtilClass")?,
                    u.text("transformSize"),
                )?,
                &[
                    u.path(this, &["layoutFeatures", "layoutWidth"])?,
                    u.get(this, "_height")?,
                    u.path(this, &["transform", "matrix"])?,
                ],
            )?;
        }
        Ok(Number(u.number(if u.truth(p) {
            u.get(p, "x")?
        } else {
            u.base_get(this, "mx.core.FlexBitmap", "width")?
        })))
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "width")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "width", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutWidth", value)?;
            u.set(
                u.get(this, "layoutFeatures")?,
                "layoutScaleX",
                if !u.equals(u.get(this, "measuredWidth")?, Number(0.0)) {
                    Number((u.number(value)) / (u.number(u.get(this, "measuredWidth")?)))
                } else {
                    Number(0.0)
                },
            )?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut p = Null;
        if u.get(this, "layoutFeatures")?.missing() {
            return Ok(Number(u.number(u.base_get(
                this,
                "mx.core.FlexBitmap",
                "height",
            )?)));
        }
        if !u
            .get(u.class("mx.core.BitmapAsset")?, "MatrixUtilClass")?
            .missing()
        {
            p = u.call(
                u.at(
                    u.get(u.class("mx.core.BitmapAsset")?, "MatrixUtilClass")?,
                    u.text("transformSize"),
                )?,
                &[
                    u.path(this, &["layoutFeatures", "layoutWidth"])?,
                    u.get(this, "_height")?,
                    u.path(this, &["transform", "matrix"])?,
                ],
            )?;
        }
        Ok(Number(u.number(if u.truth(p) {
            u.get(p, "y")?
        } else {
            u.base_get(this, "mx.core.FlexBitmap", "height")?
        })))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "height")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "height", value)?;
        } else {
            u.set(this, "_height", value)?;
            u.set(
                u.get(this, "layoutFeatures")?,
                "layoutScaleY",
                if !u.equals(u.get(this, "measuredHeight")?, Number(0.0)) {
                    Number((u.number(value)) / (u.number(u.get(this, "measuredHeight")?)))
                } else {
                    Number(0.0)
                },
            )?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_rotation_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "rotationX")?
            } else {
                u.path(this, &["layoutFeatures", "layoutRotationX"])?
            },
        )))
    }

    fn set_rotation_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "rotationX")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "rotationX", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutRotationX", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_rotation_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "rotationY")?
            } else {
                u.path(this, &["layoutFeatures", "layoutRotationY"])?
            },
        )))
    }

    fn set_rotation_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "rotationY")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "rotationY", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutRotationY", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_rotation_z(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "rotationZ")?
            } else {
                u.path(this, &["layoutFeatures", "layoutRotationZ"])?
            },
        )))
    }

    fn set_rotation_z(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "rotationZ")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "rotationZ", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutRotationZ", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_rotation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "rotation")?
            } else {
                u.path(this, &["layoutFeatures", "layoutRotationZ"])?
            },
        )))
    }

    fn set_rotation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "rotation")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "rotation", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutRotationZ", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "scaleX")?
            } else {
                u.path(this, &["layoutFeatures", "layoutScaleX"])?
            },
        )))
    }

    fn set_scale_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "scaleX")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "scaleX", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutScaleX", value)?;
            u.set(
                u.get(this, "layoutFeatures")?,
                "layoutWidth",
                Number(
                    (u.number(u.send(u.class("Math")?, "abs", &[value])?))
                        * (u.number(u.get(this, "measuredWidth")?)),
                ),
            )?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "scaleY")?
            } else {
                u.path(this, &["layoutFeatures", "layoutScaleY"])?
            },
        )))
    }

    fn set_scale_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "scaleY")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "scaleY", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutScaleY", value)?;
            u.set(
                this,
                "_height",
                Number(
                    (u.number(u.send(u.class("Math")?, "abs", &[value])?))
                        * (u.number(u.get(this, "measuredHeight")?)),
                ),
            )?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_scale_z(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.get(this, "layoutFeatures")?.missing() {
                u.base_get(this, "mx.core.FlexBitmap", "scaleZ")?
            } else {
                u.path(this, &["layoutFeatures", "layoutScaleZ"])?
            },
        )))
    }

    fn set_scale_z(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "scaleZ")?, value) {
            return Ok(Undefined);
        }
        if u.get(this, "layoutFeatures")?.missing() {
            u.base_set(this, "mx.core.FlexBitmap", "scaleZ", value)?;
        } else {
            u.set(u.get(this, "layoutFeatures")?, "layoutScaleZ", value)?;
            u.send(this, "validateTransformMatrix", &[])?;
        }
        Ok(Undefined)
    }

    fn get_layout_direction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_layoutDirection")?, Kind::String))
    }

    fn set_layout_direction(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_layoutDirection")?) {
            return Ok(Undefined);
        }
        u.set(this, "_layoutDirection", value)?;
        u.send(this, "invalidateLayoutDirection", &[])?;
        Ok(Undefined)
    }

    fn get_measured_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "bitmapData")?) {
            return Ok(Number(u.number(u.path(this, &["bitmapData", "height"])?)));
        }
        Ok(Number(0.0))
    }

    fn get_measured_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "bitmapData")?) {
            return Ok(Number(u.number(u.path(this, &["bitmapData", "width"])?)));
        }
        Ok(Number(0.0))
    }

    fn invalidate_layout_direction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mirror: Value;
        let mut p = u.get(this, "parent")?;

        while u.truth(p) {
            u.iteration()?;
            if u.is(p, u.class("mx.core.ILayoutDirectionElement")?) {
                mirror = Flag(u.truth({
                    let test = {
                        let test = Flag(!u.get(this, "_layoutDirection")?.missing());
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(
                                !u.get(
                                    u.cast(p, u.class("mx.core.ILayoutDirectionElement")?),
                                    "layoutDirection",
                                )?
                                .missing(),
                            )
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(
                            u.get(this, "_layoutDirection")?,
                            u.get(
                                u.cast(p, u.class("mx.core.ILayoutDirectionElement")?),
                                "layoutDirection",
                            )?,
                        ))
                    }
                }));
                if (u.truth(mirror)) && (u.get(this, "layoutFeatures")?.missing()) {
                    u.send(this, "initAdvancedLayoutFeatures", &[])?;
                    if !u.get(this, "layoutFeatures")?.missing() {
                        u.set(u.get(this, "layoutFeatures")?, "mirror", mirror)?;
                        u.send(this, "validateTransformMatrix", &[])?;
                    }
                } else if (!(u.truth(mirror))) && (u.truth(u.get(this, "layoutFeatures")?)) {
                    u.set(u.get(this, "layoutFeatures")?, "mirror", mirror)?;
                    u.send(this, "validateTransformMatrix", &[])?;
                    u.set(this, "layoutFeatures", Null)?;
                }
                break;
            }
            p = u.get(p, "parent")?;
        }
        Ok(Undefined)
    }

    fn move_(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        u.set(this, "x", x)?;
        u.set(this, "y", y)?;
        Ok(Undefined)
    }

    fn set_actual_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_width = Number(u.number(Value::arg(args, 0)));
        let new_height = Number(u.number(Value::arg(args, 1)));
        u.set(this, "width", new_width)?;
        u.set(this, "height", new_height)?;
        Ok(Undefined)
    }

    fn added_handler(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateLayoutDirection", &[])?;
        Ok(Undefined)
    }

    fn init_advanced_layout_features(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let app_domain: Value;
        let features: Value;
        if u.get(this, "layoutFeaturesClass")?.missing() {
            app_domain = u.get(u.class("ApplicationDomain")?, "currentDomain")?;
            if u.truth(u.send(
                app_domain,
                "hasDefinition",
                &[u.text("mx.core::AdvancedLayoutFeatures")],
            )?) {
                u.set(
                    this,
                    "layoutFeaturesClass",
                    u.cast(
                        u.send(
                            app_domain,
                            "getDefinition",
                            &[u.text("mx.core::AdvancedLayoutFeatures")],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            }
            if u.get(u.class("mx.core.BitmapAsset")?, "MatrixUtilClass")?
                .missing()
                && u.truth(u.send(
                    app_domain,
                    "hasDefinition",
                    &[u.text("mx.utils::MatrixUtil")],
                )?)
            {
                u.set(
                    u.class("mx.core.BitmapAsset")?,
                    "MatrixUtilClass",
                    u.cast(
                        u.send(
                            app_domain,
                            "getDefinition",
                            &[u.text("mx.utils::MatrixUtil")],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            }
        }
        if !u.get(this, "layoutFeaturesClass")?.missing() {
            features = u.construct(u.get(this, "layoutFeaturesClass")?, &[])?;
            u.set(features, "layoutScaleX", u.get(this, "scaleX")?)?;
            u.set(features, "layoutScaleY", u.get(this, "scaleY")?)?;
            u.set(features, "layoutScaleZ", u.get(this, "scaleZ")?)?;
            u.set(features, "layoutRotationX", u.get(this, "rotationX")?)?;
            u.set(features, "layoutRotationY", u.get(this, "rotationY")?)?;
            u.set(features, "layoutRotationZ", u.get(this, "rotation")?)?;
            u.set(features, "layoutX", u.get(this, "x")?)?;
            u.set(features, "layoutY", u.get(this, "y")?)?;
            u.set(features, "layoutZ", u.get(this, "z")?)?;
            u.set(features, "layoutWidth", u.get(this, "width")?)?;
            u.set(this, "_height", u.get(this, "height")?)?;
            u.set(this, "layoutFeatures", features)?;
        }
        Ok(Undefined)
    }

    fn validate_transform_matrix(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "layoutFeatures")?.missing() {
            if u.truth(u.path(this, &["layoutFeatures", "is3D"])?) {
                u.set(
                    u.base_get(this, "mx.core.FlexBitmap", "transform")?,
                    "matrix3D",
                    u.path(this, &["layoutFeatures", "computedMatrix3D"])?,
                )?;
            } else {
                u.set(
                    u.base_get(this, "mx.core.FlexBitmap", "transform")?,
                    "matrix",
                    u.path(this, &["layoutFeatures", "computedMatrix"])?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VERSION", u.text("4.6.0.23201"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_data = args.first().copied().unwrap_or(Null);
        let pixel_snapping = u.coerce(args.get(1).copied().unwrap_or(u.text("auto")), Kind::String);
        let smoothing = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let app_domain: Value;
        u.set(this, "_layoutDirection", u.text("ltr"))?;
        u.base_init(
            this,
            "mx.core.FlexBitmap",
            &[bitmap_data, pixel_snapping, smoothing],
        )?;
        if u.get(u.class("mx.core.BitmapAsset")?, "FlexVersionClass")?
            .missing()
        {
            app_domain = u.get(u.class("ApplicationDomain")?, "currentDomain")?;
            if u.truth(u.send(
                app_domain,
                "hasDefinition",
                &[u.text("mx.core::FlexVersion")],
            )?) {
                u.set(
                    u.class("mx.core.BitmapAsset")?,
                    "FlexVersionClass",
                    u.cast(
                        u.send(
                            app_domain,
                            "getDefinition",
                            &[u.text("mx.core::FlexVersion")],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            }
        }
        if (u.truth(u.get(u.class("mx.core.BitmapAsset")?, "FlexVersionClass")?))
            && (u.compare(
                u.at(
                    u.get(u.class("mx.core.BitmapAsset")?, "FlexVersionClass")?,
                    u.text("compatibilityVersion"),
                )?,
                u.at(
                    u.get(u.class("mx.core.BitmapAsset")?, "FlexVersionClass")?,
                    u.text("VERSION_4_0"),
                )?,
                Comparison::GreaterEqual,
            ))
        {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED")?,
                    u.get(this, "addedHandler")?,
                ],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod flex_bitmap {
    use super::*;
    pub const FLEX_BITMAP: Panel = Panel {
        name: "mx.core.FlexBitmap",
        base: "Bitmap",
        interfaces: &[],
        shared: &[Field("VERSION", Kind::String)],
        instance: &[Method("toString", to_string)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                u.class("mx.utils.NameUtil")?,
                "displayObjectToString",
                &[this],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VERSION", u.text("4.6.0.23201"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_data = args.first().copied().unwrap_or(Null);
        let pixel_snapping = u.coerce(args.get(1).copied().unwrap_or(u.text("auto")), Kind::String);
        let smoothing = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        u.base_init(this, "Bitmap", &[bitmap_data, pixel_snapping, smoothing])?;
        match (|| -> Reply<Option<Value>> {
            u.set(
                this,
                "name",
                u.send(u.class("mx.utils.NameUtil")?, "createUniqueName", &[this])?,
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
}

pub const I_ASSET_LAYOUT_FEATURES: Panel = Panel {
    name: "mx.core.IAssetLayoutFeatures",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_FLEX_ASSET: Panel = Panel {
    name: "mx.core.IFlexAsset",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_FLEX_DISPLAY_OBJECT: Panel = Panel {
    name: "mx.core.IFlexDisplayObject",
    base: "Object",
    interfaces: &["IBitmapDrawable", "IEventDispatcher"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_LAYOUT_DIRECTION_ELEMENT: Panel = Panel {
    name: "mx.core.ILayoutDirectionElement",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_REPEATER_CLIENT: Panel = Panel {
    name: "mx.core.IRepeaterClient",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
