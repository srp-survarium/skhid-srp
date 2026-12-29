use super::*;

pub mod core_list {
    use super::*;
    pub const CORE_LIST: Panel = Panel {
        name: "scaleform.clik.controls.CoreList",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("isScroll", Kind::Boolean),
            Field("_selectedIndex", Kind::Int),
            Field("_newSelectedIndex", Kind::Int),
            Field("_dataProvider", Kind::Reference),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_itemRenderer", Kind::Reference),
            Field("_itemRendererName", Kind::String),
            Field("_renderers", Kind::Reference),
            Field("_usingExternalRenderers", Kind::Boolean),
            Field("_totalRenderers", Kind::Uint),
            Field("_state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("container", Kind::Reference),
            Method("initialize", initialize),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("itemRendererName", get_item_renderer_name),
            Write("itemRendererName", set_item_renderer_name),
            Read("itemRenderer", get_item_renderer),
            Write("itemRenderer", set_item_renderer),
            Write("itemRendererInstanceName", set_item_renderer_instance_name),
            Write("itemRendererList", set_item_renderer_list),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Read("availableWidth", get_available_width),
            Read("availableHeight", get_available_height),
            Method("scrollToIndex", scroll_to_index),
            Method("scrollToSelected", scroll_to_selected),
            Method("itemToLabel", item_to_label),
            Method("getRendererAt", get_renderer_at),
            Method("invalidateRenderers", invalidate_renderers),
            Method("invalidateSelectedIndex", invalidate_selected_index),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("refreshData", refresh_data),
            Method("updateSelectedIndex", update_selected_index),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("drawLayout", draw_layout),
            Method("drawRenderers", draw_renderers),
            Method("createRenderer", create_renderer),
            Method("setupRenderer", setup_renderer),
            Method("cleanUpRenderer", clean_up_renderer),
            Method("dispatchItemEvent", dispatch_item_event),
            Method("handleDataChange", handle_data_change),
            Method("handleItemClick", handle_item_click),
            Method("handleMouseWheel", handle_mouse_wheel),
            Method("scrollList", scroll_list),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
        )?;
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_item_renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_itemRendererName")?, Kind::String))
    }

    fn set_item_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        let class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
        if !class_ref.missing() {
            u.set(this, "itemRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn get_item_renderer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_itemRenderer")
    }

    fn set_item_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_itemRenderer", value)?;
        u.send(this, "invalidateRenderers", &[])?;
        Ok(Undefined)
    }

    fn set_item_renderer_instance_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut clip: Value;
        if ((value.missing()) || (u.equals(value, u.text(""))))
            || (u.get(this, "parent")?.missing())
        {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        let mut new_renderers = u.construct(u.class("Vector")?, &[])?;

        while u.truth({
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            i
        }) {
            u.iteration()?;
            clip = u.cast(
                u.send(
                    u.get(this, "parent")?,
                    "getChildByName",
                    &[u.plus(value, i)],
                )?,
                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
            );
            if clip.missing() {
                if u.equals(i, Number(0.0)) {
                    continue;
                }
                break;
            }
            u.send(new_renderers, "push", &[clip])?;
        }
        if u.equals(u.get(new_renderers, "length")?, Number(0.0)) {
            if u.truth(u.get(this, "componentInspectorSetting")?) {
                return Ok(Undefined);
            }
            new_renderers = Null;
        }
        u.set(this, "itemRendererList", new_renderers)?;
        Ok(Undefined)
    }

    fn set_item_renderer_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut l: Value;
        let mut i: Value;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.send(
                    this,
                    "cleanUpRenderer",
                    &[u.send(this, "getRendererAt", &[i])?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        u.set(this, "_usingExternalRenderers", Flag(!value.missing()))?;
        u.set(this, "_renderers", value)?;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.send(
                    this,
                    "setupRenderer",
                    &[u.send(this, "getRendererAt", &[i])?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.set(
                this,
                "_totalRenderers",
                u.path(this, &["_renderers", "length"])?,
            )?;
        }
        u.send(this, "invalidateRenderers", &[])?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.equals(u.get(this, "_selectedIndex")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("listIndexChange"),
                    Flag(true),
                    Flag(false),
                    u.get(this, "_selectedIndex")?,
                    Number(-1.0),
                    Number(-1.0),
                    u.send(this, "getRendererAt", &[u.get(this, "_selectedIndex")?])?,
                    u.at(u.get(this, "dataProvider")?, u.get(this, "_selectedIndex")?)?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let l: Value;
        let mut i: Value;
        let mut renderer: Value;
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.send(
            this,
            "setState",
            &[
                if u.truth(u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?) {
                    u.text("default")
                } else {
                    u.text("disabled")
                },
            ],
        )?;
        if !u.get(this, "_renderers")?.missing() {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                renderer = u.send(this, "getRendererAt", &[i])?;
                u.set(renderer, "enabled", u.get(this, "enabled")?)?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn get_data_provider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dataProvider")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_dataProvider")?, value) {
            return Ok(Undefined);
        }
        if !u.get(this, "_dataProvider")?.missing() {
            u.send(
                u.get(this, "_dataProvider")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleDataChange")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_dataProvider", value)?;
        if u.get(this, "_dataProvider")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_dataProvider")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleDataChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_labelField")?, Kind::String))
    }

    fn set_label_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_labelField", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_labelFunction")
    }

    fn set_label_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelFunction", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_available_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_width")?)))
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_height")?)))
    }

    fn scroll_to_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn scroll_to_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
        Ok(Undefined)
    }

    fn item_to_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if item.missing() {
            return Ok(u.text(""));
        }
        if !u.get(this, "_labelFunction")?.missing() {
            return Ok(u.coerce(u.send(this, "_labelFunction", &[item])?, Kind::String));
        }
        if ((!u.get(this, "_labelField")?.missing()) && (u.has(u.get(this, "_labelField")?, item)))
            && (!u.at(item, u.get(this, "_labelField")?)?.missing())
        {
            return Ok(u.coerce(u.at(item, u.get(this, "_labelField")?)?, Kind::String));
        }
        Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String))
    }

    fn get_renderer_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        if u.get(this, "_renderers")?.missing() {
            return Ok(Null);
        }
        let new_index = Number(f64::from(
            u.int(Number((u.number(index)) - (u.number(offset)))) as u32,
        ));
        if u.compare(
            new_index,
            u.path(this, &["_renderers", "length"])?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Null);
        }
        Ok(u.cast(
            u.at(u.get(this, "_renderers")?, new_index)?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        ))
    }

    fn invalidate_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("renderers")])?;
        Ok(Undefined)
    }

    fn invalidate_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("selectedIndex")])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK CoreList "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if u.get(this, "container")?.missing() {
            u.set(this, "container", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
        }
        u.set(this, "tabEnabled", {
            let test = u.get(this, "_focusable")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        })?;
        u.set(this, "tabChildren", Flag(false))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.get(this, "handleMouseWheel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let l: Value;
        let mut renderer: Value;
        let mut display_object: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?) {
            u.send(this, "updateSelectedIndex", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?)
            && u.truth(u.get(this, "_newFrame")?)
        {
            u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
            u.set(this, "_newFrame", Null)?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("renderers")])?))
        {
            if !u.get(this, "_renderers")?.missing() {
                l = Number(f64::from(
                    u.int(u.path(this, &["_renderers", "length"])?) as u32
                ));
                i = Number(0.0);

                while u.compare(i, l, Comparison::Less) {
                    u.iteration()?;
                    renderer = u.send(this, "getRendererAt", &[i])?;
                    u.send(this, "cleanUpRenderer", &[renderer])?;
                    display_object = u.cast(renderer, u.class("DisplayObject")?);
                    if u.truth(u.send(u.get(this, "container")?, "contains", &[display_object])?) {
                        u.send(u.get(this, "container")?, "removeChild", &[display_object])?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            }
            u.set(this, "_renderers", u.construct(u.class("Vector")?, &[])?)?;
            u.send(this, "invalidateData", &[])?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            u.send(this, "removeChild", &[u.get(this, "container")?])?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleX",
                Number((1.0) / (u.number(u.get(this, "scaleX")?))),
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleY",
                Number((1.0) / (u.number(u.get(this, "scaleY")?))),
            )?;
            u.set(
                this,
                "_totalRenderers",
                u.send(
                    this,
                    "calculateRendererTotal",
                    &[
                        u.get(this, "availableWidth")?,
                        u.get(this, "availableHeight")?,
                    ],
                )?,
            )?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
            u.send(this, "invalidateData", &[])?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("renderers"), u.text("size")])?))
        {
            u.send(this, "drawRenderers", &[u.get(this, "_totalRenderers")?])?;
            u.send(this, "drawLayout", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "refreshData", &[])?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        Ok(Undefined)
    }

    fn refresh_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_selected_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let height = Number(u.number(Value::arg(args, 1)));
        Ok(Number(f64::from(u.int(Number(f64::from(
            (u.int(Number((u.number(height)) / (20.0)))).wrapping_shr(0_i32 as u32),
        ))) as u32)))
    }

    fn draw_layout(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut display_object: Value;
        if u.get(this, "_itemRenderer")?.missing() {
            return Ok(Undefined);
        }
        let mut i = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));

        while u.compare(i, u.get(this, "_totalRenderers")?, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "createRenderer", &[i])?;
            if renderer.missing() {
                break;
            }
            u.send(u.get(this, "_renderers")?, "push", &[renderer])?;
            u.send(
                u.get(this, "container")?,
                "addChild",
                &[u.cast(renderer, u.class("DisplayObject")?)],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let l = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));
        i = Number(f64::from(u.int(Number((u.number(l)) - (1.0)))));

        while u.compare(i, u.get(this, "_totalRenderers")?, Comparison::GreaterEqual) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            if !renderer.missing() {
                u.send(this, "cleanUpRenderer", &[renderer])?;
                display_object = u.cast(renderer, u.class("DisplayObject")?);
                if u.truth(u.send(u.get(this, "container")?, "contains", &[display_object])?) {
                    u.send(u.get(this, "container")?, "removeChild", &[display_object])?;
                }
            }
            u.send(u.get(this, "_renderers")?, "splice", &[i, Number(1.0)])?;
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        Ok(Undefined)
    }

    fn create_renderer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer = u.cast(
            u.construct(u.get(this, "_itemRenderer")?, &[])?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        );
        if renderer.missing() {
            return Ok(Null);
        }
        u.send(this, "setupRenderer", &[renderer])?;
        Ok(renderer)
    }

    fn setup_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        u.set(renderer, "owner", this)?;
        u.set(renderer, "focusTarget", this)?;
        u.set(renderer, "tabEnabled", Flag(false))?;
        u.set(renderer, "doubleClickEnabled", Flag(true))?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.text("buttonPress"),
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleItemClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            u.send(
                renderer,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "handleMouseWheel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn clean_up_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        u.set(renderer, "owner", Null)?;
        u.set(renderer, "focusTarget", Null)?;
        u.set(renderer, "doubleClickEnabled", Flag(false))?;
        u.send(
            renderer,
            "removeEventListener",
            &[u.text("buttonPress"), u.get(this, "dispatchItemEvent")?],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[u.text("buttonClick"), u.get(this, "handleItemClick")?],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.get(this, "handleMouseWheel")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn dispatch_item_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut type_ = Null;

        'choice1: {
            let case_value = u.get(event, "type")?;
            let choice = if case_value == u.text("buttonPress") {
                0
            } else if case_value == u.text("buttonClick") {
                1
            } else if case_value == u.get(u.class("MouseEvent")?, "ROLL_OVER")? {
                2
            } else if case_value == u.get(u.class("MouseEvent")?, "ROLL_OUT")? {
                3
            } else if case_value == u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")? {
                4
            } else {
                5
            };
            if choice == 0 {
                type_ = u.text("itemPress");
                break 'choice1;
            }
            if choice <= 1 {
                type_ = u.text("itemClick");
                break 'choice1;
            }
            if choice <= 2 {
                type_ = u.text("itemRollOver");
                break 'choice1;
            }
            if choice <= 3 {
                type_ = u.text("itemRollOut");
                break 'choice1;
            }
            if choice <= 4 {
                type_ = u.text("itemDoubleClick");
                break 'choice1;
            }
            if choice <= 5 {
                return Ok(Flag(true));
            }
        }
        let renderer = u.cast(
            u.get(event, "currentTarget")?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        );
        let mut controller_idx = Number(0.0);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            controller_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "controllerIdx",
            )?) as u32));
        } else if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            controller_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                "mouseIdx",
            )?) as u32));
        }
        let mut button_idx = Number(0.0);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            button_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "buttonIdx",
            )?) as u32));
        } else if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            button_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                "buttonIdx",
            )?) as u32));
        }
        let mut is_keyboard = Flag(false);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            is_keyboard = Flag(u.truth(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "isKeyboard",
            )?));
        }
        let new_event = u.construct(
            u.class("scaleform.clik.events.ListEvent")?,
            &[
                type_,
                Flag(false),
                Flag(true),
                u.get(renderer, "index")?,
                Number(0.0),
                u.get(renderer, "index")?,
                renderer,
                u.at(u.get(this, "dataProvider")?, u.get(renderer, "index")?)?,
                controller_idx,
                button_idx,
                is_keyboard,
            ],
        )?;
        Ok(Flag(u.truth(u.send(
            this,
            "dispatchEvent",
            &[new_event],
        )?)))
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn handle_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let index = Number(u.number(u.get(
            u.cast(
                u.get(event, "currentTarget")?,
                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
            ),
            "index",
        )?));
        if u.truth(u.builtin(Builtin::IsNan, &[index])?) {
            return Ok(Undefined);
        }
        if u.truth(u.send(this, "dispatchItemEvent", &[event])?) {
            u.set(this, "selectedIndex", index)?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_wheel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "isScroll")?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "scrollList",
            &[
                if u.compare(u.get(event, "delta")?, Number(0.0), Comparison::Greater) {
                    Number(1.0)
                } else {
                    Number(-1.0)
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn scroll_list(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let states = u.list(args.get(0..).unwrap_or_default());

        let only_state: Value;
        let mut this_state: Value;
        if u.equals(u.get(states, "length")?, Number(1.0)) {
            only_state = u.coerce(
                u.send(u.at(states, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "_state")?, only_state))
                && (u.truth(u.at(u.get(this, "_labelHash")?, only_state)?))
            {
                u.set(this, "_state", u.set(this, "_newFrame", only_state)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            this_state = u.coerce(u.send(u.at(states, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_state)?) {
                u.set(this, "_state", u.set(this, "_newFrame", this_state)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "isScroll", Flag(true))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.set(this, "_newSelectedIndex", Number(-1.0))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.set(this, "_itemRendererName", u.text("DefaultListItemRenderer"))?;
        u.set(this, "_state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod label {
    use super::*;
    pub const LABEL: Panel = Panel {
        name: "scaleform.clik.controls.Label",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("constraintsDisabled", Kind::Boolean),
            Field("_text", Kind::String),
            Field("_autoSize", Kind::String),
            Field("isHtml", Kind::Boolean),
            Field("state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("textField", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("text", get_text),
            Write("text", set_text),
            Read("htmlText", get_html_text),
            Write("htmlText", set_html_text),
            Read("autoSize", get_auto_size),
            Write("autoSize", set_auto_size),
            Read("length", get_length),
            Read("defaultState", get_default_state),
            Method("appendText", append_text),
            Method("appendHtml", append_html),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("calculateWidth", calculate_width),
            Method("alignForAutoSize", align_for_auto_size),
            Method("draw", draw),
            Method("updateText", update_text),
            Method("updateAfterStateChange", update_after_state_change),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(this, "mouseEnabled", u.set(this, "mouseChildren", value)?)?;
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if value.missing() {
            u.equals(value, u.text(""));
        }
        u.set(this, "isHtml", Flag(false))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_html_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_html_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if value.missing() {
            u.equals(value, u.text(""));
        }
        u.set(this, "isHtml", Flag(true))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_autoSize")?, Kind::String))
    }

    fn set_auto_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_autoSize")?) {
            return Ok(Undefined);
        }
        u.set(this, "_autoSize", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "length"])?) as u32,
        )))
    }

    fn get_default_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !(u.truth(u.get(this, "enabled")?)) {
                u.text("disabled")
            } else {
                if u.truth(u.get(this, "focused")?) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            },
            Kind::String,
        ))
    }

    fn append_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "isHtml", Flag(false))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn append_html(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "isHtml", Flag(true))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK Label "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
                ],
            )?;
        }
        u.set(this, "focusable", Flag(false))?;
        Ok(Undefined)
    }

    fn calculate_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element = Null;
        if (u.get(this, "constraints")?.missing()) || (u.get(this, "textField")?.missing()) {
            return Ok(Number(u.number(u.get(this, "actualWidth")?)));
        }
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            element = u.send(
                u.get(this, "constraints")?,
                "getElement",
                &[u.text("textField")],
            )?;
        }
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                u.path(this, &["textField", "textWidth"])?,
                u.get(element, "left")?,
                u.get(element, "right")?,
                Number(5.0),
            ])],
        )?));
        Ok(Number(u.number(w)))
    }

    fn align_for_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let old_right: Value;
        let old_center: Value;
        if ((!(u.truth(u.get(this, "initialized")?)))
            || (u.equals(
                u.get(this, "_autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )))
            || (u.get(this, "textField")?.missing())
        {
            return Ok(Undefined);
        }
        let old_width = Number(u.number(u.get(this, "_width")?));
        let new_width =
            Number(u.number(u.set(this, "_width", u.send(this, "calculateWidth", &[])?)?));
        'choice1: {
            let case_value = u.get(this, "_autoSize")?;
            let choice = if case_value == u.get(u.class("TextFieldAutoSize")?, "RIGHT")? {
                0
            } else if case_value == u.get(u.class("TextFieldAutoSize")?, "CENTER")? {
                1
            } else {
                2
            };
            if choice == 0 {
                old_right = Number(u.number(u.plus(u.get(this, "x")?, old_width)));
                u.set(
                    this,
                    "x",
                    Number((u.number(old_right)) - (u.number(new_width))),
                )?;
                break 'choice1;
            }
            if choice <= 1 {
                old_center = Number(
                    u.number(u.plus(u.get(this, "x")?, Number((u.number(old_width)) * (0.5)))),
                );
                u.set(
                    this,
                    "x",
                    Number((u.number(old_center)) - ((u.number(new_width)) * (0.5))),
                )?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
            }
            u.send(this, "updateAfterStateChange", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ComponentEvent")?,
                    &[u.text("stateChange")],
                )?],
            )?;
            u.send(this, "invalidate", &[u.text("size")])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateText", &[])?;
            if !u.equals(
                u.get(this, "autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            ) {
                u.send(this, "alignForAutoSize", &[])?;
                u.send(this, "invalidateSize", &[])?;
            }
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.get(this, "_text")?.missing()) && (!u.get(this, "textField")?.missing()) {
            if u.truth(u.get(this, "isHtml")?) {
                u.set(u.get(this, "textField")?, "htmlText", u.get(this, "_text")?)?;
            } else {
                u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            }
        }
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if (!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?)))
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textField"), u.get(this, "textField")?],
            )?;
        }
        u.send(this, "updateText", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ComponentEvent")?,
                &[u.text("stateChange")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let states = u.list(args.get(0..).unwrap_or_default());

        let only_state: Value;
        let mut this_state: Value;
        if u.equals(u.get(states, "length")?, Number(1.0)) {
            only_state = u.coerce(
                u.send(u.at(states, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "state")?, only_state))
                && (u.truth(u.at(u.get(this, "_labelHash")?, only_state)?))
            {
                u.set(this, "state", u.set(this, "_newFrame", only_state)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            this_state = u.coerce(u.send(u.at(states, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_state)?) {
                u.set(this, "state", u.set(this, "_newFrame", this_state)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_autoSize", u.text("none"))?;
        u.set(this, "state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod text_input {
    use super::*;
    pub const TEXT_INPUT: Panel = Panel {
        name: "scaleform.clik.controls.TextInput",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("defaultTextFormat", Kind::Reference),
            Field("constraintsDisabled", Kind::Boolean),
            Field("_text", Kind::String),
            Field("_displayAsPassword", Kind::Boolean),
            Field("_maxChars", Kind::Uint),
            Field("_editable", Kind::Boolean),
            Field("_selectable", Kind::Boolean),
            Field("_actAsButton", Kind::Boolean),
            Field("_alwaysShowSelection", Kind::Boolean),
            Field("_isHtml", Kind::Boolean),
            Field("_state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("_textFormat", Kind::Reference),
            Field("_usingDefaultTextFormat", Kind::Boolean),
            Field("_defaultText", Kind::String),
            Field("hscroll", Kind::Number),
            Field("textField", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Write("textSize", set_text_size),
            Read("text", get_text),
            Write("text", set_text),
            Read("htmlText", get_html_text),
            Write("htmlText", set_html_text),
            Read("defaultText", get_default_text),
            Write("defaultText", set_default_text),
            Read("displayAsPassword", get_display_as_password),
            Write("displayAsPassword", set_display_as_password),
            Read("maxChars", get_max_chars),
            Write("maxChars", set_max_chars),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("editable", get_editable),
            Write("editable", set_editable),
            Read("tabEnabled", get_tab_enabled),
            Write("tabEnabled", set_tab_enabled),
            Read("tabIndex", get_tab_index),
            Write("tabIndex", set_tab_index),
            Read("actAsButton", get_act_as_button),
            Write("actAsButton", set_act_as_button),
            Read("alwaysShowSelection", get_always_show_selection),
            Write("alwaysShowSelection", set_always_show_selection),
            Read("length", get_length),
            Read("defaultState", get_default_state),
            Method("getTextFormat", get_text_format),
            Method("appendText", append_text),
            Method("appendHtml", append_html),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("updateTextField", update_text_field),
            Method("handleTextFieldFocusIn", handle_text_field_focus_in),
            Method("updateText", update_text),
            Method("setState", set_state),
            Method("updateAfterStateChange", update_after_state_change),
            Method("handleRollOver", handle_roll_over),
            Method("handleRollOut", handle_roll_out),
            Method("handleMouseDown", handle_mouse_down),
            Method("handleTextChange", handle_text_change),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "tabEnabled",
            Flag(false),
        )?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", u.get(this, "enabled")?)?,
        )?;
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        u.set(
            this,
            "_textFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        u.set(
            this,
            "defaultTextFormat",
            u.construct(u.class("TextFormat")?, &[])?,
        )?;
        u.set(u.get(this, "defaultTextFormat")?, "italic", Flag(true))?;
        u.set(
            u.get(this, "defaultTextFormat")?,
            "color",
            Number(11184810.0),
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(this, "mouseChildren", value)?;
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "tabEnabled",
            Flag(false),
        )?;
        u.set(this, "tabChildren", u.get(this, "_focusable")?)?;
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_focusable", value)?;
        if (!(u.truth(u.get(this, "_focusable")?))) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabChildren", Flag(false))?;
        }
        u.send(this, "changeFocus", &[])?;
        if (u.truth(u.get(this, "_focusable")?)) && (u.truth(u.get(this, "editable")?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_text_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(u.get(this, "_textFormat")?, "size", value)?;
        u.set(u.get(this, "defaultTextFormat")?, "size", value)?;
        if ((u.truth(u.get(this, "_focused")?)) || (!u.equals(u.get(this, "_text")?, u.text(""))))
            || (u.equals(u.get(this, "_defaultText")?, u.text("")))
        {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFormat")?,
            )?;
            u.send(
                u.get(this, "textField")?,
                "setTextFormat",
                &[u.get(this, "_textFormat")?],
            )?;
        } else {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "defaultTextFormat")?,
            )?;
            u.send(
                u.get(this, "textField")?,
                "setTextFormat",
                &[u.get(this, "defaultTextFormat")?],
            )?;
        }
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_isHtml", Flag(false))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_html_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_html_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_isHtml", Flag(true))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_default_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_defaultText")?, Kind::String))
    }

    fn set_default_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_defaultText", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_display_as_password(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_displayAsPassword")?)))
    }

    fn set_display_as_password(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_displayAsPassword", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "displayAsPassword", value)?;
        }
        Ok(Undefined)
    }

    fn get_max_chars(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_maxChars")?) as u32)))
    }

    fn set_max_chars(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_maxChars", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "maxChars", value)?;
        }
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "selectable",
                u.get(this, "_selectable")?,
            )?;
        }
        u.set(this, "focusable", value)?;
        Ok(Undefined)
    }

    fn get_editable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_editable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_editable", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "type",
                if (u.truth(u.get(this, "_editable")?)) && (u.truth(u.get(this, "enabled")?)) {
                    u.get(u.class("TextFieldType")?, "INPUT")?
                } else {
                    u.get(u.class("TextFieldType")?, "DYNAMIC")?
                },
            )?;
        }
        u.set(this, "focusable", value)?;
        Ok(Undefined)
    }

    fn get_tab_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["textField", "tabEnabled"])?)))
    }

    fn set_tab_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "textField")?, "tabEnabled", value)?;
        Ok(Undefined)
    }

    fn get_tab_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "tabIndex"])?),
        )))
    }

    fn set_tab_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "textField")?, "tabIndex", value)?;
        Ok(Undefined)
    }

    fn get_act_as_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_actAsButton")?)))
    }

    fn set_act_as_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_actAsButton")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_actAsButton", value)?;
        if u.truth(value) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "handleRollOver")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "handleRollOut")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "handleRollOver")?,
                    Flag(false),
                ],
            )?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "handleRollOut")?,
                    Flag(false),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn get_always_show_selection(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_alwaysShowSelection")?)))
    }

    fn set_always_show_selection(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_alwaysShowSelection", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "alwaysShowSelection", value)?;
        }
        Ok(Undefined)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "length"])?) as u32,
        )))
    }

    fn get_default_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !(u.truth(u.get(this, "enabled")?)) {
                u.text("disabled")
            } else {
                if u.truth(u.get(this, "focused")?) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            },
            Kind::String,
        ))
    }

    fn get_text_format(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_textFormat")
    }

    fn append_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "_isHtml", Flag(false))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn append_html(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "_isHtml", Flag(true))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut nex_space_pos: Value;
        let next_space_line: Value;
        let caret_line: Value;
        let nex_caret_pos: Value;
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        let nav_equivalent = u.coerce(u.path(event, &["details", "navEquivalent"])?, Kind::String);
        if (((u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
        )) || (u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?,
        ))) && (u.truth(u.get(details, "ctrlKey")?)))
            && (u.equals(u.get(details, "value")?, u.text("keyDown")))
        {
            if u.equals(
                nav_equivalent,
                u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
            ) {
                nex_space_pos = Number(f64::from(u.int(u.send(
                    u.path(this, &["textField", "text"])?,
                    "indexOf",
                    &[u.text(" "), u.path(this, &["textField", "caretIndex"])?],
                )?)));
                if u.equals(nex_space_pos, Number(-1.0)) {
                    nex_space_pos =
                        Number(f64::from(u.int(u.path(this, &["textField", "length"])?)));
                }
                caret_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[u.path(this, &["textField", "caretIndex"])?],
                )?)));
                next_space_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[nex_space_pos],
                )?)));
                if u.compare(caret_line, next_space_line, Comparison::Less) {
                    nex_caret_pos = Number(f64::from(u.int(Number(
                        (u.number(u.plus(
                            u.send(u.get(this, "textField")?, "getLineOffset", &[caret_line])?,
                            u.send(u.get(this, "textField")?, "getLineLength", &[caret_line])?,
                        ))) - (2.0),
                    ))));
                    if !u.equals(
                        u.path(this, &["textField", "caretIndex"])?,
                        u.plus(nex_caret_pos, Number(1.0)),
                    ) {
                        nex_space_pos = Number(f64::from(u.int(nex_caret_pos)));
                    } else {
                        nex_space_pos = Number(f64::from(u.int(Number(
                            (u.number(u.send(
                                u.get(this, "textField")?,
                                "getLineOffset",
                                &[u.plus(caret_line, Number(1.0))],
                            )?)) - (1.0),
                        ))));
                    }
                }
            } else {
                nex_space_pos = Number(f64::from(
                    u.int(u.path(this, &["textField", "caretIndex"])?),
                ));

                while u.compare(nex_space_pos, Number(0.0), Comparison::Greater) {
                    u.iteration()?;
                    if u.equals(
                        u.send(
                            u.path(this, &["textField", "text"])?,
                            "charAt",
                            &[Number((u.number(nex_space_pos)) - (2.0))],
                        )?,
                        u.text(" "),
                    ) {
                        break;
                    }
                    nex_space_pos =
                        Number(f64::from(u.int(Number((u.number(nex_space_pos)) - 1.0))));
                }
                caret_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[u.path(this, &["textField", "caretIndex"])?],
                )?)));
                next_space_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[nex_space_pos],
                )?)));
                if u.compare(caret_line, next_space_line, Comparison::Greater) {
                    nex_caret_pos = Number(f64::from(u.int(u.plus(
                        u.send(u.get(this, "textField")?, "getLineOffset", &[caret_line])?,
                        Number(1.0),
                    ))));
                    if !u.equals(
                        u.path(this, &["textField", "caretIndex"])?,
                        Number((u.number(nex_caret_pos)) - (1.0)),
                    ) {
                        nex_space_pos = Number(f64::from(u.int(nex_caret_pos)));
                    } else {
                        nex_space_pos = Number(f64::from(u.int(u.send(
                            u.get(this, "textField")?,
                            "getLineOffset",
                            &[caret_line],
                        )?)));
                    }
                }
            }
            if !u.equals(nex_space_pos, Number(-1.0)) {
                u.send(
                    u.get(this, "textField")?,
                    "setSelection",
                    &[nex_space_pos, nex_space_pos],
                )?;
                u.set(event, "handled", Flag(true))?;
            }
        }
        if ((u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
        )) && (u.equals(
            u.path(this, &["textField", "caretIndex"])?,
            u.path(this, &["textField", "selectionEndIndex"])?,
        ))) && (!u.equals(
            u.path(this, &["textField", "selectionEndIndex"])?,
            u.path(this, &["textField", "selectionBeginIndex"])?,
        )) {
            u.set(event, "handled", Flag(true))?;
        }
        if (u.equals(u.get(details, "value")?, u.text("keyDown")))
            || (u.equals(u.get(details, "value")?, u.text("keyHold")))
        {
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK TextInput "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
                ],
            )?;
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleTextFieldFocusIn")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if (u.truth(u.get(this, "focusable")?)) && (u.truth(u.get(this, "editable")?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        u.send(
            this,
            "setState",
            &[u.get(this, "defaultState")?, u.text("default")],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
            }
            u.send(this, "updateAfterStateChange", &[])?;
            u.send(this, "updateTextField", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ComponentEvent")?,
                    &[u.text("stateChange")],
                )?],
            )?;
            u.send(this, "invalidate", &[u.text("size")])?;
        } else if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateText", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn update_text_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "textField")?.missing() {
            return Ok(Undefined);
        }
        u.send(this, "updateText", &[])?;
        u.set(
            u.get(this, "textField")?,
            "maxChars",
            u.get(this, "_maxChars")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "alwaysShowSelection",
            u.get(this, "_alwaysShowSelection")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "selectable",
            if u.truth(u.get(this, "enabled")?) {
                {
                    let test = u.get(this, "_editable")?;
                    if u.truth(test) {
                        test
                    } else {
                        u.get(this, "_selectable")?
                    }
                }
            } else {
                u.get(this, "enabled")?
            },
        )?;
        u.set(
            u.get(this, "textField")?,
            "type",
            if (u.truth(u.get(this, "_editable")?)) && (u.truth(u.get(this, "enabled")?)) {
                u.get(u.class("TextFieldType")?, "INPUT")?
            } else {
                u.get(u.class("TextFieldType")?, "DYNAMIC")?
            },
        )?;
        u.set(u.get(this, "textField")?, "tabEnabled", {
            let test = {
                let test = u.get(this, "_editable")?;
                if !u.truth(test) {
                    test
                } else {
                    u.get(this, "enabled")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_focusable")?
            }
        })?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleTextChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.send(
            u.get(this, "textField")?,
            "hasEventListener",
            &[u.get(u.class("FocusEvent")?, "FOCUS_IN")?],
        )?) {
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                    u.get(this, "handleTextFieldFocusIn")?,
                    Flag(false),
                ],
            )?;
        }
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleTextFieldFocusIn")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_text_field_focus_in(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.send(
                u.class("scaleform.clik.managers.FocusHandler")?,
                "getInstance",
                &[],
            )?,
            "setFocus",
            &[this],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) && (u.truth(u.get(this, "_usingDefaultTextFormat")?))
        {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFormat")?,
            )?;
            u.set(this, "_usingDefaultTextFormat", Flag(false))?;
            if (u.truth(u.get(this, "_displayAsPassword")?))
                && (!(u.truth(u.path(this, &["textField", "displayAsPassword"])?)))
            {
                u.set(u.get(this, "textField")?, "displayAsPassword", Flag(true))?;
            }
        }
        if !u.equals(u.get(this, "_text")?, u.text("")) {
            if u.truth(u.get(this, "_isHtml")?) {
                u.set(u.get(this, "textField")?, "htmlText", u.get(this, "_text")?)?;
            } else {
                u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            }
        } else {
            u.set(u.get(this, "textField")?, "text", u.text(""))?;
            if (!(u.truth(u.get(this, "_focused")?)))
                && (!u.equals(u.get(this, "_defaultText")?, u.text("")))
            {
                if u.truth(u.get(this, "_displayAsPassword")?) {
                    u.set(u.get(this, "textField")?, "displayAsPassword", Flag(false))?;
                }
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.get(this, "_defaultText")?,
                )?;
                u.set(this, "_usingDefaultTextFormat", Flag(true))?;
                if !u.get(this, "defaultTextFormat")?.missing() {
                    u.send(
                        u.get(this, "textField")?,
                        "setTextFormat",
                        &[u.get(this, "defaultTextFormat")?],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let states = u.list(args.get(0..).unwrap_or_default());

        let only_state: Value;
        let mut this_state: Value;
        if u.equals(u.get(states, "length")?, Number(1.0)) {
            only_state = u.coerce(
                u.send(u.at(states, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "_state")?, only_state))
                && (u.truth(u.at(u.get(this, "_labelHash")?, only_state)?))
            {
                u.set(this, "_state", u.set(this, "_newFrame", only_state)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            this_state = u.coerce(u.send(u.at(states, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_state)?) {
                u.set(this, "_state", u.set(this, "_newFrame", this_state)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let num_controllers: Value;
        let mut i: Value;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "constraints")?,
            "updateElement",
            &[u.text("textField"), u.get(this, "textField")?],
        )?;
        if u.truth(u.get(this, "_focused")?) {
            if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
                num_controllers = Number(f64::from(
                    u.int(u.get(u.class("scaleform.gfx.Extensions")?, "numControllers")?) as u32,
                ));
                i = Number(0.0);

                while u.compare(i, num_controllers, Comparison::Less) {
                    u.iteration()?;
                    if u.equals(
                        u.send(u.class("scaleform.gfx.FocusManager")?, "getFocus", &[i])?,
                        this,
                    ) {
                        u.send(
                            u.class("scaleform.gfx.FocusManager")?,
                            "setFocus",
                            &[u.get(this, "textField")?, i],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            } else {
                u.set(u.get(this, "stage")?, "focus", u.get(this, "textField")?)?;
            }
        }
        Ok(Undefined)
    }

    fn handle_roll_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("over")])?;
        Ok(Undefined)
    }

    fn handle_roll_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("out"), u.text("default")])?;
        Ok(Undefined)
    }

    fn handle_mouse_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            u.send(
                u.class("scaleform.gfx.FocusManager")?,
                "setFocus",
                &[
                    u.get(this, "textField")?,
                    u.get(
                        u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                        "mouseIdx",
                    )?,
                ],
            )?;
        } else {
            u.set(u.get(this, "stage")?, "focus", u.get(this, "textField")?)?;
        }
        Ok(Undefined)
    }

    fn handle_text_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_text",
            if u.truth(u.get(this, "_isHtml")?) {
                u.path(this, &["textField", "htmlText"])?
            } else {
                u.path(this, &["textField", "text"])?
            },
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_text", u.text(""))?;
        u.set(this, "_editable", Flag(true))?;
        u.set(this, "_selectable", Flag(true))?;
        u.set(this, "_state", u.text("default"))?;
        u.set(this, "_usingDefaultTextFormat", Flag(true))?;
        u.set(this, "_defaultText", u.text(""))?;
        u.set(this, "hscroll", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}
