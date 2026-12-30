use super::*;

pub mod icon {
    use super::*;
    pub const ICON: Panel = Panel {
        name: "survarium.core.Icon",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_bmp", Kind::Reference),
            Method("onAdded", on_added),
            Read("bitmap", get_bitmap),
            Method("applyImage", apply_image),
            Method("reload", reload),
            Method("clear", clear),
            Method("loadImage", load_image),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: None,
        create: None,
    };

    fn on_added(_: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);

        Ok(Undefined)
    }

    fn get_bitmap(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_bmp")
    }

    fn apply_image(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let icon = Value::arg(args, 0);
        if u.truth(u.get(icon, "bitmap")?) {
            u.send(
                this,
                "loadImage",
                &[u.construct(
                    u.class("Bitmap")?,
                    &[u.path(icon, &["bitmap", "bitmapData"])?],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn reload(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_bmp")?) {
            u.send(this, "addChild", &[u.get(this, "_bmp")?])?;
        }
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_bmp")?)) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "_bmp")?, "bitmapData", Null)?;
        u.send(this, "removeChild", &[u.get(this, "_bmp")?])?;
        u.set(this, "_bmp", Null)?;
        Ok(Undefined)
    }

    fn load_image(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bmp = Value::arg(args, 0);
        if !u.get(this, "_bmp")?.missing() {
            u.send(this, "removeChild", &[u.get(this, "_bmp")?])?;
        }
        u.set(this, "_bmp", bmp)?;
        u.send(this, "addChild", &[u.get(this, "_bmp")?])?;
        Ok(Undefined)
    }

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_clone = u.construct(u.class("survarium.core.Icon")?, &[])?;
        if u.truth(u.get(this, "_bmp")?) {
            u.send(
                v_clone,
                "loadImage",
                &[u.construct(
                    u.class("Bitmap")?,
                    &[u.path(this, &["_bmp", "bitmapData"])?],
                )?],
            )?;
        }
        Ok(v_clone)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[Icon "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }
}
