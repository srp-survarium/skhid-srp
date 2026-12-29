use super::*;

pub mod dropdown_menu {
    use super::*;
    pub const DROPDOWN_MENU: Panel = Panel {
        name: "scaleform.clik.controls.DropdownMenu",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("dropdown", Kind::Reference),
            Field("itemRenderer", Kind::Reference),
            Field("scrollBar", Kind::Reference),
            Field("menuWrapping", Kind::String),
            Field("menuDirection", Kind::String),
            Field("menuWidth", Kind::Number),
            Field("menuMargin", Kind::Number),
            Field("menuRowCount", Kind::Number),
            Field("menuRowsFixed", Kind::Boolean),
            Field("menuPadding", Kind::Reference),
            Field("menuOffset", Kind::Reference),
            Field("thumbOffsetTop", Kind::Number),
            Field("thumbOffsetBottom", Kind::Number),
            Field("_selectedIndex", Kind::Int),
            Field("_dataProvider", Kind::Reference),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_popup", Kind::Reference),
            Field("_dropdownRef", Kind::Reference),
            Method("initialize", initialize),
            Read("autoRepeat", get_auto_repeat),
            Write("autoRepeat", set_auto_repeat),
            Read("data", get_data),
            Write("data", set_data),
            Read("label", get_label),
            Write("label", set_label),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Write("inspectableMenuPadding", set_inspectable_menu_padding),
            Write("inspectableMenuOffset", set_inspectable_menu_offset),
            Write("inspectableThumbOffset", set_inspectable_thumb_offset),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Method("itemToLabel", item_to_label),
            Method("open", open),
            Method("close", close),
            Method("invalidateSelectedIndex", invalidate_selected_index),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("handleClick", handle_click),
            Method("handleDataChange", handle_data_change),
            Method("populateText", populate_text),
            Method("updateLabel", update_label),
            Method("handleStageClick", handle_stage_click),
            Method("showDropdown", show_dropdown),
            Method("hideDropdown", hide_dropdown),
            Method("handleMenuItemClick", handle_menu_item_click),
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
        u.set(
            this,
            "menuOffset",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[Number(0.0), Number(0.0), Number(0.0), Number(0.0)],
            )?,
        )?;
        u.set(
            this,
            "menuPadding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[Number(0.0), Number(0.0), Number(0.0), Number(0.0)],
            )?,
        )?;
        u.base_send(this, "scaleform.clik.controls.Button", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn set_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.text(""))
    }

    fn set_label(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.Button",
            "selected",
        )?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "selected", value)?;
        Ok(Undefined)
    }

    fn get_toggle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.Button",
            "toggle",
        )?)))
    }

    fn set_toggle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "toggle", value)?;
        Ok(Undefined)
    }

    fn set_inspectable_menu_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "menuPadding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[
                    u.get(value, "top")?,
                    u.get(value, "right")?,
                    u.get(value, "bottom")?,
                    u.get(value, "left")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_inspectable_menu_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "menuOffset",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[
                    u.get(value, "top")?,
                    u.get(value, "right")?,
                    u.get(value, "bottom")?,
                    u.get(value, "left")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_inspectable_thumb_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "thumbOffsetTop",
            Number(u.number(u.get(value, "top")?)),
        )?;
        u.set(
            this,
            "thumbOffsetBottom",
            Number(u.number(u.get(value, "bottom")?)),
        )?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        let list: Value;
        let scroll_offset: Value;
        if u.equals(u.get(this, "_selectedIndex")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        if !u.get(this, "_dropdownRef")?.missing() {
            list = u.cast(
                u.get(this, "_dropdownRef")?,
                u.class("scaleform.clik.controls.CoreList")?,
            );
            scroll_offset = Number(f64::from(u.int(
                if u.is(list, u.class("scaleform.clik.controls.ScrollingList")?) {
                    u.get(
                        u.cast(list, u.class("scaleform.clik.controls.ScrollingList")?),
                        "scrollPosition",
                    )?
                } else {
                    Number(0.0)
                },
            ) as u32));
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
                        u.send(
                            list,
                            "getRendererAt",
                            &[u.get(this, "_selectedIndex")?, scroll_offset],
                        )?,
                        u.at(
                            u.get(this, "_dataProvider")?,
                            u.get(this, "_selectedIndex")?,
                        )?,
                    ],
                )?],
            )?;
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
        let item_count = Number(f64::from(
            u.int(u.path(this, &["_dataProvider", "length"])?),
        ));
        if ((!(u.truth(u.get(this, "menuRowsFixed")?)))
            && (u.compare(item_count, Number(0.0), Comparison::Greater)))
            && (u.compare(item_count, u.get(this, "menuRowCount")?, Comparison::Less))
        {
            u.set(this, "menuRowCount", item_count)?;
        }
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

    fn item_to_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if item.missing() {
            return Ok(u.text(""));
        }
        if !u.get(this, "_labelFunction")?.missing() {
            return Ok(u.coerce(u.send(this, "_labelFunction", &[item])?, Kind::String));
        }
        if u.is(item, u.class("String")?) {
            return Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String));
        }
        if (!u.get(this, "_labelField")?.missing())
            && (!u.at(item, u.get(this, "_labelField")?)?.missing())
        {
            return Ok(u.coerce(u.at(item, u.get(this, "_labelField")?)?, Kind::String));
        }
        Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String))
    }

    fn open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "selected", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleStageClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "showDropdown", &[])?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "selected", Flag(false))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleStageClick")?,
                Flag(false),
            ],
        )?;
        u.send(this, "hideDropdown", &[])?;
        Ok(Undefined)
    }

    fn invalidate_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("selectedIndex")])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        if (!u.get(this, "_dropdownRef")?.missing()) && (u.truth(u.get(this, "selected")?)) {
            u.send(u.get(this, "_dropdownRef")?, "handleInput", &[event])?;
            if u.truth(u.get(event, "handled")?) {
                return Ok(Undefined);
            }
        }
        u.base_send(
            this,
            "scaleform.clik.controls.Button",
            "handleInput",
            &[event],
        )?;
        let details = u.get(event, "details")?;
        let key_press = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(
                    u.class("scaleform.clik.constants.NavigationCode")?,
                    "ESCAPE",
                )? {
                0
            } else {
                1
            };
            if choice == 0 && u.truth(u.get(this, "selected")?) {
                if u.truth(key_press) {
                    u.send(this, "close", &[])?;
                }
                u.set(event, "handled", Flag(true))?;
            }
            if choice <= 1 {
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK DropdownMenu "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
        {
            u.send(
                u.get(this, "_dataProvider")?,
                "requestItemAt",
                &[u.get(this, "_selectedIndex")?, u.get(this, "populateText")?],
            )?;
            u.send(this, "invalidateData", &[])?;
        }
        u.base_send(this, "scaleform.clik.controls.Button", "draw", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "changeFocus", &[])?;
        if (u.truth(u.get(this, "_selected")?)) && (u.truth(u.get(this, "_dropdownRef")?)) {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_selected")?)) {
            u.send(this, "open", &[])?;
        } else {
            u.send(this, "close", &[])?;
        }
        u.base_send(this, "scaleform.clik.controls.Button", "handleClick", &[])?;
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn populate_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.send(this, "updateLabel", &[item])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.set(this, "_label", u.send(this, "itemToLabel", &[item])?)?;
        Ok(Undefined)
    }

    fn handle_stage_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.send(
            this,
            "contains",
            &[u.cast(u.get(event, "target")?, u.class("DisplayObject")?)],
        )?) {
            return Ok(Undefined);
        }
        if u.truth(u.send(
            u.get(this, "_dropdownRef")?,
            "contains",
            &[u.cast(u.get(event, "target")?, u.class("DisplayObject")?)],
        )?) {
            return Ok(Undefined);
        }
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn show_dropdown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut menu = Null;
        let class_ref: Value;
        if u.get(this, "dropdown")?.missing() {
            return Ok(Undefined);
        }
        if (u.is(u.get(this, "dropdown")?, u.class("String")?))
            && (!u.equals(u.get(this, "dropdown")?, u.text("")))
        {
            class_ref = u.cast(
                u.builtin(
                    Builtin::Definition,
                    &[u.send(u.get(this, "dropdown")?, "toString", &[])?],
                )?,
                u.class("Class")?,
            );
            if !class_ref.missing() {
                menu = u.cast(
                    u.construct(class_ref, &[])?,
                    u.class("scaleform.clik.controls.CoreList")?,
                );
            }
        }
        if u.truth(menu) {
            if (u.is(u.get(this, "itemRenderer")?, u.class("String")?))
                && (!u.equals(u.get(this, "itemRenderer")?, u.text("")))
            {
                u.set(
                    menu,
                    "itemRenderer",
                    u.cast(
                        u.builtin(
                            Builtin::Definition,
                            &[u.send(u.get(this, "itemRenderer")?, "toString", &[])?],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            } else if u.is(u.get(this, "itemRenderer")?, u.class("Class")?) {
                u.set(
                    menu,
                    "itemRenderer",
                    u.cast(u.get(this, "itemRenderer")?, u.class("Class")?),
                )?;
            }
            if (u.is(u.get(this, "scrollBar")?, u.class("String")?))
                && (!u.equals(u.get(this, "scrollBar")?, u.text("")))
            {
                u.set(
                    menu,
                    "scrollBar",
                    u.cast(
                        u.builtin(
                            Builtin::Definition,
                            &[u.send(u.get(this, "scrollBar")?, "toString", &[])?],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            } else if u.is(u.get(this, "scrollBar")?, u.class("Class")?) {
                u.set(
                    menu,
                    "scrollBar",
                    u.cast(u.get(this, "scrollBar")?, u.class("Class")?),
                )?;
            }
            u.set(menu, "selectedIndex", u.get(this, "_selectedIndex")?)?;
            u.set(
                menu,
                "width",
                if u.equals(u.get(this, "menuWidth")?, Number(-1.0)) {
                    u.add(&[
                        u.get(this, "width")?,
                        u.path(this, &["menuOffset", "left"])?,
                        u.path(this, &["menuOffset", "right"])?,
                    ])
                } else {
                    u.get(this, "menuWidth")?
                },
            )?;
            u.set(menu, "dataProvider", u.get(this, "_dataProvider")?)?;
            u.set(menu, "padding", u.get(this, "menuPadding")?)?;
            u.set(menu, "wrapping", u.get(this, "menuWrapping")?)?;
            u.set(menu, "margin", u.get(this, "menuMargin")?)?;
            u.set(
                menu,
                "thumbOffset",
                u.record(&[
                    ("top", u.get(this, "thumbOffsetTop")?),
                    ("bottom", u.get(this, "thumbOffsetBottom")?),
                ]),
            )?;
            u.set(menu, "focusTarget", this)?;
            u.set(
                menu,
                "rowCount",
                if u.compare(u.get(this, "menuRowCount")?, Number(1.0), Comparison::Less) {
                    Number(5.0)
                } else {
                    u.get(this, "menuRowCount")?
                },
            )?;
            u.set(menu, "labelField", u.get(this, "_labelField")?)?;
            u.set(menu, "labelFunction", u.get(this, "_labelFunction")?)?;
            u.send(
                menu,
                "addEventListener",
                &[
                    u.text("itemClick"),
                    u.get(this, "handleMenuItemClick")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(this, "_dropdownRef", menu)?;
            u.send(
                u.class("scaleform.clik.managers.PopUpManager")?,
                "show",
                &[
                    menu,
                    u.plus(u.get(this, "x")?, u.path(this, &["menuOffset", "left"])?),
                    if u.equals(u.get(this, "menuDirection")?, u.text("down")) {
                        u.add(&[
                            u.get(this, "y")?,
                            u.get(this, "height")?,
                            u.path(this, &["menuOffset", "top"])?,
                        ])
                    } else {
                        u.plus(
                            Number(
                                (u.number(u.get(this, "y")?))
                                    - (u.number(u.path(this, &["_dropdownRef", "height"])?)),
                            ),
                            u.path(this, &["menuOffset", "bottom"])?,
                        )
                    },
                    u.get(this, "parent")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn hide_dropdown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_dropdownRef")?) {
            u.send(
                u.path(this, &["_dropdownRef", "parent"])?,
                "removeChild",
                &[u.get(this, "_dropdownRef")?],
            )?;
            u.set(this, "_dropdownRef", Undefined)?;
        }
        Ok(Undefined)
    }

    fn handle_menu_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(this, "selectedIndex", u.get(event, "index")?)?;
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "dropdown", u.text("CLIKScrollingList"))?;
        u.set(this, "itemRenderer", u.text("CLIKListItemRenderer"))?;
        u.set(this, "menuWrapping", u.text("normal"))?;
        u.set(this, "menuDirection", u.text("down"))?;
        u.set(this, "menuWidth", Number(-1.0))?;
        u.set(this, "menuMargin", Number(1.0))?;
        u.set(this, "menuRowCount", Number(5.0))?;
        u.set(this, "menuRowsFixed", Flag(true))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        Ok(Undefined)
    }
}

pub mod option_stepper {
    use super::*;
    pub const OPTION_STEPPER: Panel = Panel {
        name: "scaleform.clik.controls.OptionStepper",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("selectedItem", Kind::Reference),
            Field("_dataProvider", Kind::Reference),
            Field("_selectedIndex", Kind::Number),
            Field("_newSelectedIndex", Kind::Int),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("_constraintsDisabled", Kind::Boolean),
            Field("textField", Kind::Reference),
            Field("nextBtn", Kind::Reference),
            Field("prevBtn", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Method("itemToLabel", item_to_label),
            Method("invalidateSelectedIndex", invalidate_selected_index),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("updateSelectedIndex", update_selected_index),
            Method("refreshData", refresh_data),
            Method("handleDataChange", handle_data_change),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateLabel", update_label),
            Method("updateSelectedItem", update_selected_item),
            Method("populateText", populate_text),
            Method("onNext", on_next),
            Method("onPrev", on_prev),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_constraintsDisabled")?)) {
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
        u.set(
            this,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
        )?;
        u.base_send(this, "scaleform.clik.controls.ToolTip", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.ToolTip",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.controls.ToolTip", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.controls.ToolTip", "enabled", value)?;
        u.set(this, "mouseEnabled", u.get(this, "enabled")?)?;
        u.set(this, "tabEnabled", {
            let test = u.get(this, "_focusable")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        })?;
        u.send(
            this,
            "gotoAndPlay",
            &[if u.truth(value) {
                if u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            } else {
                u.text("disabled")
            }],
        )?;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        u.send(this, "updateAfterStateChange", &[])?;
        u.set(
            u.get(this, "prevBtn")?,
            "enabled",
            u.set(u.get(this, "nextBtn")?, "enabled", value)?,
        )?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.ToolTip", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_data_provider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dataProvider")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !u.equals(u.get(this, "_dataProvider")?, value) {
            if !u.get(this, "_dataProvider")?.missing() {
                u.send(
                    u.get(this, "_dataProvider")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("Event")?, "CHANGE")?,
                        u.get(this, "handleDataChange")?,
                    ],
                )?;
            }
            u.set(this, "_dataProvider", value)?;
            u.set(this, "selectedItem", Null)?;
            if u.get(this, "_dataProvider")?.missing() {
                return Ok(Undefined);
            }
            u.send(
                u.get(this, "_dataProvider")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleDataChange")?,
                ],
            )?;
        }
        u.send(this, "invalidateData", &[])?;
        u.send(this, "updateSelectedItem", &[])?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let new_index = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                        value,
                    ],
                )?,
            ],
        )?));
        if (u.equals(new_index, u.get(this, "_selectedIndex")?))
            || (u.equals(new_index, u.get(this, "_newSelectedIndex")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_newSelectedIndex", new_index)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn get_label_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_labelField")?, Kind::String))
    }

    fn set_label_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_labelField", value)?;
        u.send(this, "updateLabel", &[])?;
        Ok(Undefined)
    }

    fn get_label_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_labelFunction")
    }

    fn set_label_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelFunction", value)?;
        u.send(this, "updateLabel", &[])?;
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

    fn invalidate_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("selectedIndex")])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.compare(
                    u.get(this, "_selectedIndex")?,
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    Comparison::Less,
                ) {
                    if u.truth(key_press) {
                        u.send(this, "onNext", &[Null])?;
                    }
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.compare(
                    u.get(this, "_selectedIndex")?,
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    if u.truth(key_press) {
                        u.send(this, "onPrev", &[Null])?;
                    }
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(key_press)) {
                    u.set(this, "selectedIndex", Number(0.0))?;
                }
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(key_press)) {
                    u.set(
                        this,
                        "selectedIndex",
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    )?;
                }
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK OptionStepper "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        if !(u.truth(u.get(this, "_constraintsDisabled")?)) {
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
            u.get(this, "nextBtn")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onNext")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "prevBtn")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onPrev")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "tabEnabled", u.get(this, "_focusable")?)?;
        u.set(this, "tabChildren", Flag(false))?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "enabled",
            u.set(u.get(this, "nextBtn")?, "enabled", u.get(this, "enabled")?)?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "autoRepeat",
            u.set(u.get(this, "nextBtn")?, "autoRepeat", Flag(true))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "focusable",
            u.set(u.get(this, "nextBtn")?, "focusable", Flag(false))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "focusTarget",
            u.set(u.get(this, "nextBtn")?, "focusTarget", this)?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "tabEnabled",
            u.set(u.get(this, "nextBtn")?, "tabEnabled", Flag(false))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "mouseEnabled",
            u.set(u.get(this, "nextBtn")?, "mouseEnabled", Flag(true))?,
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?) {
            u.send(this, "updateSelectedIndex", &[])?;
        }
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
            u.send(this, "invalidate", &[u.text("data")])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "refreshData", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            if !(u.truth(u.get(this, "_constraintsDisabled")?)) {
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
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        u.set(
            u.get(this, "prevBtn")?,
            "displayFocus",
            u.set(
                u.get(this, "nextBtn")?,
                "displayFocus",
                Flag(u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater)),
            )?,
        )?;
        Ok(Undefined)
    }

    fn update_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.get(this, "_selectedIndex")?,
            u.get(this, "_newSelectedIndex")?,
        ) {
            return Ok(Undefined);
        }
        let last_index = Number(f64::from(u.int(u.get(this, "_selectedIndex")?)));
        u.set(this, "_selectedIndex", u.get(this, "_newSelectedIndex")?)?;
        u.send(
            this,
            "dispatchEventAndSound",
            &[u.construct(
                u.class("scaleform.clik.events.IndexEvent")?,
                &[
                    u.text("clikIndexChange"),
                    Flag(true),
                    Flag(false),
                    u.get(this, "_selectedIndex")?,
                    last_index,
                    u.at(u.get(this, "dataProvider")?, u.get(this, "_selectedIndex")?)?,
                ],
            )?],
        )?;
        u.send(this, "updateSelectedItem", &[])?;
        Ok(Undefined)
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_dataProvider")?,
            "requestItemAt",
            &[u.get(this, "_selectedIndex")?, u.get(this, "populateText")?],
        )?;
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateSize", &[])?;
        u.send(this, "updateLabel", &[])?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?,
        )?;
        if (!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "_constraintsDisabled")?)))
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textField"), u.get(this, "textField")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "selectedItem")?.missing() {
            return Ok(Undefined);
        }
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.send(this, "itemToLabel", &[u.get(this, "selectedItem")?])?,
            )?;
        }
        Ok(Undefined)
    }

    fn update_selected_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn populate_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.set(this, "selectedItem", item)?;
        u.send(this, "updateLabel", &[])?;
        u.send(
            this,
            "dispatchEventAndSound",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn on_next(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "selectedIndex",
            u.plus(u.get(this, "selectedIndex")?, Number(1.0)),
        )?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn on_prev(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "selectedIndex",
            Number((u.number(u.get(this, "selectedIndex")?)) - (1.0)),
        )?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        let frame_label: Value;
        let mut candidate: Value;
        if u.equals(u.get(rest, "length")?, Number(1.0)) {
            frame_label = u.coerce(
                u.send(u.at(rest, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "_state")?, frame_label))
                && (u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?))
            {
                u.set(this, "_state", u.set(this, "_newFrame", frame_label)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            candidate = u.coerce(u.send(u.at(rest, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, candidate)?) {
                u.set(this, "_state", u.set(this, "_newFrame", candidate)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectedIndex", Number(0.0))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.set(this, "_state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.controls.ToolTip", &[])?;
        Ok(Undefined)
    }
}

pub mod tool_tip {
    use super::*;
    pub const TOOL_TIP: Panel = Panel {
        name: "scaleform.clik.controls.ToolTip",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IToolTip"],
        shared: &[
            Field("_tip_interval", Kind::Reference),
            Field("_lastTarget", Kind::Reference),
            Write("delay", set_delay),
            Read("delay", get_delay),
        ],
        instance: &[
            Field("tipEnabled", Kind::Boolean),
            Field("_tip_content", Kind::Reference),
            Field("_tip_contentName", Kind::String),
            Field("_data", Kind::Reference),
            Field("_tooltipRenderer", Kind::Reference),
            Field("_tooltipRendererName", Kind::String),
            Field("_tipRenderer", Kind::Reference),
            Field("isOver", Kind::Boolean),
            Read("tooltipRendererName", get_tooltip_renderer_name),
            Write("tooltipRendererName", set_tooltip_renderer_name),
            Write("tipData", set_tip_data),
            Read("tipData", get_tip_data),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("showTip", show_tip),
            Method("placeTip", place_tip),
            Method("handleMouseMoveOverTip", handle_mouse_move_over_tip),
            Method("handleMouseMoveOutTip", handle_mouse_move_out_tip),
            Method("handleMouseMoveTip", handle_mouse_move_tip),
            Method("handleDeleted", handle_deleted),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_delay(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "_tip_interval")?, "delay", value)?;
        Ok(Undefined)
    }

    fn get_delay(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_tip_interval", "delay"])?),
        )))
    }

    fn get_tooltip_renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_tooltipRendererName")?, Kind::String))
    }

    fn set_tooltip_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let mut class_ref = Null;
        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        if !class_ref.missing() {
            u.set(this, "_tooltipRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn set_tip_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        Ok(Undefined)
    }

    fn get_tip_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "handleMouseMoveOverTip")?,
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
                u.get(this, "handleMouseMoveOutTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleDeleted")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?)
            && u.truth(u.get(this, "_tooltipRenderer")?)
        {
            if u.get(this, "_data")?.missing() {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                    "reset",
                    &[],
                )?;
            }
            if (u.truth(u.get(this, "_tipRenderer")?)) && (u.truth(u.get(this, "_data")?)) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
        }
        Ok(Undefined)
    }

    fn show_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "tipEnabled")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_tooltipRenderer")?) {
            u.set(
                this,
                "_tipRenderer",
                u.construct(u.get(this, "_tooltipRenderer")?, &[])?,
            )?;
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if (!(u.truth(u.get(this, "_data")?)))
            || (u.truth(u.send(
                u.class("scaleform.clik.managers.DragManager")?,
                "inDrag",
                &[],
            )?))
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
            "reset",
            &[],
        )?;
        if !(u.truth(u.get(this, "_tip_content")?)) {
            if u.truth(u.get(this, "_data")?) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.send(
                u.get(this, "stage")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        } else {
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            u.send(
                u.get(this, "stage")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        }
        u.send(
            u.get(this, "stage")?,
            "setChildIndex",
            &[
                u.get(this, "_tip_content")?,
                Number((u.number(u.path(this, &["stage", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "placeTip", &[])?;
        Ok(Undefined)
    }

    fn place_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                if u.truth(u.get(this, "parent")?) {
                    u.path(this, &["parent", "transform", "concatenatedMatrix", "a"])?
                } else {
                    Number(1.0)
                },
            ],
        )?));
        u.set(u.get(this, "_tip_content")?, "scaleX", scale)?;
        u.set(u.get(this, "_tip_content")?, "scaleY", scale)?;
        let over = u.send(this, "getBounds", &[u.get(this, "stage")?])?;
        let gap = Number((4.0) * (u.number(scale)));
        let tip_width = Number(u.number(u.path(this, &["_tip_content", "width"])?));
        let tip_height = Number(u.number(u.path(this, &["_tip_content", "height"])?));
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    gap,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.plus(
                                u.path(this, &["stage", "mouseX"])?,
                                Number((16.0) * (u.number(scale))),
                            ),
                            Number(
                                ((u.number(u.path(this, &["stage", "stageWidth"])?))
                                    - (u.number(tip_width)))
                                    - (u.number(gap)),
                            ),
                        ],
                    )?,
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            if u.compare(
                u.add(&[u.get(over, "bottom")?, gap, tip_height]),
                u.path(this, &["stage", "stageHeight"])?,
                Comparison::LessEqual,
            ) {
                u.plus(u.get(over, "bottom")?, gap)
            } else {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        gap,
                        Number(
                            ((u.number(u.get(over, "top")?)) - (u.number(gap)))
                                - (u.number(tip_height)),
                        ),
                    ],
                )?
            },
        )?;
        Ok(Undefined)
    }

    fn handle_mouse_move_over_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "isOver")?) {
            u.send(event, "stopPropagation", &[])?;
            return Ok(Undefined);
        }
        if !(u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) {
            if (u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?))
                && (!u.equals(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    this,
                ))
            {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    "handleDeleted",
                    &[Null],
                )?;
            }
            if (u.truth(u.get(this, "_tip_content")?))
                && (u.truth(u.get(this, "stage")?))
                && u.truth(u.send(
                    u.get(this, "stage")?,
                    "contains",
                    &[u.get(this, "_tip_content")?],
                )?)
            {
                u.send(
                    u.get(this, "stage")?,
                    "removeChild",
                    &[u.get(this, "_tip_content")?],
                )?;
            }
            u.set(
                u.class("scaleform.clik.controls.ToolTip")?,
                "_lastTarget",
                this,
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
            u.send(event, "stopPropagation", &[])?;
        }
        u.set(this, "isOver", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_move_out_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        u.set(this, "isOver", Flag(false))?;
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && (u.truth(u.get(this, "stage")?))
            && (u.truth(u.send(
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.get(this, "stage")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "isOver")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && u.truth(u.send(
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?)
        {
            u.send(
                u.get(this, "stage")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_deleted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "isOver", Flag(false))?;
        if ((u.truth(u.get(this, "_tip_content")?))
            && (u.truth(u.path(this, &["_tip_content", "parent"])?)))
            && (u.truth(u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_tip_interval",
            u.construct(u.class("Timer")?, &[Number(300.0), Number(1.0)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "tipEnabled", Flag(true))?;
        u.set(this, "_tip_contentName", u.text("name"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(
            u.class("scaleform.clik.controls.ToolTip")?,
            "delay",
            Number(300.0),
        )?;
        Ok(Undefined)
    }
}
