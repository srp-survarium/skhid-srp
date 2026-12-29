use super::*;

pub mod png {
    use super::*;
    pub const PNG: Panel = Panel {
        name: "tab_panel.png",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(573.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(64.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}
