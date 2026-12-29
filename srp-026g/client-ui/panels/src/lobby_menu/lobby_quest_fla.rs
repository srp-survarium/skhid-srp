use super::*;

pub mod faction_description_background_20 {
    use super::*;
    pub const FACTION_DESCRIPTION_BACKGROUND_20: Panel = Panel {
        name: "lobby_quest_fla.faction_description_background_20",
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

pub mod quest_content_7 {
    use super::*;
    pub const QUEST_CONTENT_7: Panel = Panel {
        name: "lobby_quest_fla.questContent_7",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("scrollListReputations", Kind::Reference),
            Field("scrollList", Kind::Reference),
            Field("activeTabGlow", Kind::Reference),
            Field("selectedTabGlow", Kind::Reference),
            Method(
                "__setProp_scrollList_questContent_",
                __set_prop_scroll_list_quest_content_,
            ),
            Method(
                "__setProp_scrollListReputations_questContent_",
                __set_prop_scroll_list_reputations_quest_content_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_scroll_list_quest_content_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "scrollList")?,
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

        u.set(u.get(this, "scrollList")?, "draggable", Flag(false))?;
        u.set(u.get(this, "scrollList")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "scrollList")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "scrollList")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "scrollList")?,
            "itemRendererName",
            u.text("SrvQuestItemRenderer"),
        )?;
        u.set(
            u.get(this, "scrollList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "scrollList")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "scrollList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "scrollList")?, "rowHeight", Number(213.0))?;
        u.set(
            u.get(this, "scrollList")?,
            "scrollBar",
            u.text("SrvScrollBarSkinned"),
        )?;
        u.set(u.get(this, "scrollList")?, "scrollYPadding", Number(0.0))?;
        u.set(u.get(this, "scrollList")?, "visible", Flag(true))?;
        u.set(u.get(this, "scrollList")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "scrollList")?,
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

    fn __set_prop_scroll_list_reputations_quest_content_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "scrollListReputations")?,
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
            u.get(this, "scrollListReputations")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "buttonWidth",
            Number(141.0),
        )?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "direction",
            u.text("horizontal"),
        )?;
        u.set(u.get(this, "scrollListReputations")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "focusable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "itemRendererName",
            u.text("SrvQuestFactionTab"),
        )?;
        u.set(
            u.get(this, "scrollListReputations")?,
            "spacing",
            Number(0.0),
        )?;
        u.set(u.get(this, "scrollListReputations")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "scrollListReputations")?,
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
        u.send(this, "__setProp_scrollList_questContent_", &[])?;
        u.send(this, "__setProp_scrollListReputations_questContent_", &[])?;
        Ok(Undefined)
    }
}

pub mod timeline_17 {
    use super::*;
    pub const TIMELINE_17: Panel = Panel {
        name: "lobby_quest_fla.Timeline_17",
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
