use super::*;

pub mod char_window {
    use super::*;
    pub const CHAR_WINDOW: Panel = Panel {
        name: "survarium.char.CharWindow",
        base: "survarium.controls.UIWindow",
        interfaces: &[],
        shared: &[
            Field("_treeProps", Kind::Reference),
            Field("_treeProgress", Kind::Reference),
            Field("TABS_ROW_Y", Kind::Number),
            Field("PANE_X", Kind::Number),
            Field("PANE_Y", Kind::Number),
            Field("ROW_GAP", Kind::Number),
            Field("BUILD_ICON", Kind::Number),
            Field("PICK_CELL", Kind::Number),
            Field("PICK_PAD", Kind::Number),
            Field("RENDERER_TOP", Kind::Number),
            Field("RENDERER_H", Kind::Number),
            Field("SET_RANK_IDS", Kind::Int),
            Field("SET_SPACE", Kind::Number),
            Field("BAR_ORNAMENT", Kind::Number),
            Method("othersWindow", others_window),
            Method("kitsText", kits_text),
        ],
        instance: &[
            Field("SKILL_LEVELS", Kind::Uint),
            Field("POINTS_PER_LEVEL", Kind::Uint),
            Field("_data", Kind::Reference),
            Field("_enterName", Kind::Reference),
            Field("_treesData", Kind::Reference),
            Field("_branches", Kind::Reference),
            Field("_branchesDict", Kind::Reference),
            Field("_perkItems", Kind::Reference),
            Field("_charStats", Kind::Reference),
            Field("_startStats", Kind::Reference),
            Field("_skillContainer", Kind::Reference),
            Field("_skillRenderers", Kind::Reference),
            Field("_skillClassRenderer", Kind::Reference),
            Field("points_aviable", Kind::Int),
            Field("progressIndicator", Kind::Reference),
            Field("level_progress_bar", Kind::Reference),
            Field("backgrond", Kind::Reference),
            Field("_left", Kind::Reference),
            Field("_rith", Kind::Reference),
            Field("btn_set", Kind::Reference),
            Field("btn_reroll", Kind::Reference),
            Field("btn_cancel", Kind::Reference),
            Field("avatarList", Kind::Reference),
            Field("titulList", Kind::Reference),
            Field("btn_change_name", Kind::Reference),
            Field("btn_change_titul", Kind::Reference),
            Field("skillsTabPage", Kind::Reference),
            Field("all_factions", Kind::Reference),
            Field("_klan", Kind::Reference),
            Field("_rpvp", Kind::Reference),
            Field("_rpve", Kind::Reference),
            Field("_max_xp", Kind::Reference),
            Field("_week_pvp", Kind::Reference),
            Field("_week_pve", Kind::Reference),
            Field("_week_xp", Kind::Reference),
            Field("_last_achiv", Kind::Reference),
            Field("_total_achiv", Kind::Reference),
            Field("point_available", Kind::Reference),
            Field("point_available_value", Kind::Reference),
            Field("label", Kind::Reference),
            Field("_skillsPropDict", Kind::Reference),
            Field("_skillsArray", Kind::Reference),
            Field("_skillsProgressArray", Kind::Reference),
            Field("selectedTabGlow", Kind::Reference),
            Field("_activeSkillBranch", Kind::Int),
            Field("_skillList", Kind::Reference),
            Field("_propsDescriptor", Kind::Reference),
            Field("newSkills", Kind::Reference),
            Field("_others", Kind::Boolean),
            Field("_refusal", Kind::Reference),
            Field("buildBar", Kind::Reference),
            Field("_buildButtons", Kind::Reference),
            Field("_buildFaces", Kind::Reference),
            Field("_buildGlow", Kind::Reference),
            Field("_treeY", Kind::Number),
            Field("_stepV", Kind::Number),
            Field("_picker", Kind::Reference),
            Field("_setValue", Kind::Reference),
            Field("_setLabel", Kind::Reference),
            Field("_setRule", Kind::Reference),
            Field("_setTip", Kind::Reference),
            Field("_stockValueX", Kind::Number),
            Field("_stockLabelX", Kind::Number),
            Read("height", get_height),
            Read("width", get_width),
            Method("registerRenderer", register_renderer),
            Method("init", init),
            Method("onLocal", on_local),
            Method("makeBuildBar", make_build_bar),
            Method("makeRoomForBuilds", make_room_for_builds),
            Method("buildText", build_text),
            Method("drawBuildTabs", draw_build_tabs),
            Method("onBuildClick", on_build_click),
            Method("openPicker", open_picker),
            Method("treeOrder", tree_order),
            Method("drawPickCell", draw_pick_cell),
            Method("onPickOver", on_pick_over),
            Method("onPickOut", on_pick_out),
            Method("onPick", on_pick),
            Read("pickerView", get_picker_view),
            Method("closePicker", close_picker),
            Method("chooseBuild", choose_build),
            Method("confirmedLevel", confirmed_level),
            Method("showBuildRanks", show_build_ranks),
            Method("onBuildsChanged", on_builds_changed),
            Method("takeRanks", take_ranks),
            Method("shownSetRank", shown_set_rank),
            Method("openPool", open_pool),
            Method("setPointsLeft", set_points_left),
            Method("settlePoint", settle_point),
            Method("makeSetCounter", make_set_counter),
            Method("counterField", counter_field),
            Method("drawSetPoints", draw_set_points),
            Method("onSkillHideAntiskills", on_skill_hide_antiskills),
            Method("handleAntiskills", handle_antiskills),
            Method("getSkillRenderer", get_skill_renderer),
            Method("onSkillAntiskills", on_skill_antiskills),
            Method("onSkillUpdate", on_skill_update),
            Method("onSkillTakeBack", on_skill_take_back),
            Method("strandedSkills", stranded_skills),
            Method("showRefusal", show_refusal),
            Method("hideRefusal", hide_refusal),
            Method("setSkillProgress", set_skill_progress),
            Method("indicatorPoints", indicator_points),
            Method("getBranchUnlockedLevel", get_branch_unlocked_level),
            Method("getSpendPoints", get_spend_points),
            Method("getBranchPoints", get_branch_points),
            Method("fillSkillsProperties", fill_skills_properties),
            Method("fillSkillsProgress", fill_skills_progress),
            Method("fillSkills", fill_skills),
            Method("updateSkillsData", update_skills_data),
            Method("fillSkillsList", fill_skills_list),
            Method("lock", lock),
            Method("setNameChangeAnswer", set_name_change_answer),
            Method("setName", set_name),
            Method("showTitulList", show_titul_list),
            Method("showEditName", show_edit_name),
            Method("apply_char_stats", apply_char_stats),
            Method("resetProps", reset_props),
            Method("setPropsDescriptor", set_props_descriptor),
            Method("setCharacteristics", set_characteristics),
            Method("setAchievements", set_achievements),
            Method("setData", set_data),
            Method("createPerkTree", create_perk_tree),
            Method("set_char_stats", set_char_stats),
            Method("updateProps", update_props),
            Method("onRenderProps", on_render_props),
            Method("onPerkUpdate", on_perk_update),
            Method("createStats", create_stats),
            Method("createPerkTrees", create_perk_trees),
            Method("checkButton", check_button),
            Method("closeWindow", close_window),
            Method("showAvatars", show_avatars),
            Method("onStageClick", on_stage_click),
            Method("hideAvatars", hide_avatars),
            Method("hideTituls", hide_tituls),
            Method("setNewTitul", set_new_titul),
            Method("setNewAvatar", set_new_avatar),
            Method("onStageClickTitul", on_stage_click_titul),
            Method("scrollAchiv", scroll_achiv),
            Method("saveChanges", save_changes),
            Method("rerollChanges", reroll_changes),
            Method("cancelChanges", cancel_changes),
            Method("setPoints", set_points),
            Method("updatePerks", update_perks),
            Method("updatePerkTrees", update_perk_trees),
            Method("checkPoints", check_points),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_height(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(902.0))
    }

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(580.0))
    }

    fn register_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_skillClassRenderer", value)?;
        Ok(Undefined)
    }

    fn others_window(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ranks = Value::arg(args, 0);

        let mut prop: Value;

        let mut rank: Value;

        let mut points: Value;

        let mut branch: Value;
        let mut given: Value;
        let mut field: Value;

        if (u.get(this, "_treeProps")?.missing()) || (ranks.missing()) {
            return Ok(Null);
        }
        let props = u.record(&[]);
        {
            let iteration_values = u.get(this, "_treeProps")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                u.put(props, u.get(prop, "id")?, prop)?;
            }
        }
        let held = u.record(&[]);
        {
            let iteration_values = ranks;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                rank = u.at(iteration_values, key_of)?;
                prop = u.at(props, u.get(rank, "id")?)?;
                if (prop.missing())
                    || (u.compare(
                        u.get(rank, "value")?,
                        Number(f64::from(u.int(u.get(prop, "max_value")?) as u32)),
                        Comparison::Greater,
                    ))
                {
                    return Ok(Null);
                }
                u.put(
                    held,
                    u.get(rank, "id")?,
                    Number(f64::from(u.int(u.get(rank, "value")?) as u32)),
                )?;
            }
        }
        let values = u.list(&[]);
        let mut spent = Number(0.0);
        let branch_points = u.list(&[
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
        ]);
        {
            let iteration_values = u.get(this, "_treeProps")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                prop = u.at(iteration_values, key_of)?;
                points = Number(f64::from(u.int(Number(f64::from(
                    u.int(u.at(held, u.get(prop, "id")?)?) as u32,
                ))) as u32));
                u.send(
                    values,
                    "push",
                    &[u.record(&[("id", u.get(prop, "id")?), ("value", points)])],
                )?;
                spent = Number(f64::from(u.int(u.plus(spent, points)) as u32));
                if (u.compare(
                    u.get(prop, "branch")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                )) && (u.compare(
                    u.get(prop, "branch")?,
                    u.get(branch_points, "length")?,
                    Comparison::Less,
                )) {
                    {
                        let target_obj = branch_points;
                        let key_at = u.get(prop, "branch")?;
                        u.put(
                            target_obj,
                            key_at,
                            u.plus(u.at(target_obj, key_at)?, points),
                        )?
                    };
                }
            }
        }
        let progress = u.list(&[]);
        let mut b = Number(0.0);
        while u.compare(b, u.get(branch_points, "length")?, Comparison::Less) {
            u.iteration()?;
            branch = u.record(&[]);
            given = if !u.get(this, "_treeProgress")?.missing() {
                u.at(u.get(this, "_treeProgress")?, b)?
            } else {
                Null
            };
            {
                let iteration_values = given;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    field = u.coerce(key_of, Kind::String);
                    u.put(branch, field, u.at(given, field)?)?;
                }
            }
            u.set(branch, "points", u.at(branch_points, b)?)?;
            u.send(progress, "push", &[branch])?;
            b = Number(f64::from(u.int(Number((u.number(b)) + 1.0))));
        }
        let win = u.construct(
            u.cast(
                u.builtin(Builtin::Definition, &[u.text("SrvCharWindow")])?,
                u.class("Class")?,
            ),
            &[],
        )?;
        u.set(win, "_others", Flag(true))?;
        u.send(
            win,
            "registerRenderer",
            &[u.cast(
                u.builtin(Builtin::Definition, &[u.text("SrvSkillRendererCh")])?,
                u.class("Class")?,
            )],
        )?;
        u.send(win, "init", &[Null])?;
        u.send(win, "fillSkillsProperties", &[u.get(this, "_treeProps")?])?;
        u.send(win, "fillSkills", &[values])?;
        u.send(win, "setPoints", &[spent])?;
        u.send(win, "fillSkillsProgress", &[progress])?;
        Ok(win)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "init")?],
        )?;
        u.set(u.get(this, "btn_reroll")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btn_set")?,
            "visible",
            u.set(
                u.get(this, "btn_cancel")?,
                "visible",
                u.set(
                    u.get(this, "btn_reroll")?,
                    "visible",
                    Flag(!(u.truth(u.get(this, "_others")?))),
                )?,
            )?,
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[
                u.get(this, "point_available")?,
                if u.truth(u.get(this, "_others")?) {
                    u.text("st_srp_points_spent")
                } else {
                    u.text("points_aviable")
                },
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "label")?, u.text("abilities")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("reroll")],
        )?;
        u.set(
            u.get(this, "btn_reroll")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.send(
            u.get(this, "btn_set")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "saveChanges")?],
        )?;
        u.send(
            u.get(this, "btn_reroll")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "rerollChanges")?],
        )?;
        u.send(
            u.get(this, "btn_cancel")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "cancelChanges")?],
        )?;
        if u.truth(u.get(this, "_rith")?) {
            u.send(
                u.get(this, "_rith")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "scrollAchiv")?],
            )?;
        }
        if u.truth(u.get(this, "_left")?) {
            u.send(
                u.get(this, "_left")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "scrollAchiv")?],
            )?;
        }
        if u.truth(u.get(this, "avatarList")?) {
            u.send(
                u.path(this, &["avatarList", "btn_set"])?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "setNewAvatar")?,
                ],
            )?;
            u.send(
                u.path(this, &["avatarList", "btn_cancel"])?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "hideAvatars")?,
                ],
            )?;
            u.set(u.get(this, "avatarList")?, "visible", Flag(false))?;
        }
        if u.truth(u.get(this, "titulList")?) {
            u.set(u.get(this, "titulList")?, "visible", Flag(false))?;
            u.send(
                u.path(this, &["titulList", "btn_set"])?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "setNewTitul")?,
                ],
            )?;
            u.send(
                u.path(this, &["titulList", "btn_cancel"])?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "hideTituls")?,
                ],
            )?;
        }
        u.send(
            u.get(this, "skillsTabPage")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "updateSkillsData")?],
        )?;
        u.send(
            u.get(this, "_skillContainer")?,
            "addEventListener",
            &[u.text("skillUpdate"), u.get(this, "onSkillUpdate")?],
        )?;
        u.send(
            u.get(this, "_skillContainer")?,
            "addEventListener",
            &[u.text("skillTakeBack"), u.get(this, "onSkillTakeBack")?],
        )?;
        u.send(
            u.get(this, "_skillContainer")?,
            "addEventListener",
            &[u.text("showAntiskills"), u.get(this, "onSkillAntiskills")?],
        )?;
        u.send(
            u.get(this, "_skillContainer")?,
            "addEventListener",
            &[
                u.text("hideAntiskills"),
                u.get(this, "onSkillHideAntiskills")?,
            ],
        )?;
        if u.truth(u.get(this, "btn_change_titul")?) {
            u.send(
                u.get(this, "btn_change_titul")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "showTitulList")?,
                ],
            )?;
        }
        u.set(
            u.get(this, "skillsTabPage")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[
                    u.record(&[
                        ("name", u.text("skills_01")),
                        ("id", Number(0.0)),
                        ("index", Number(0.0)),
                        ("icon", Number(1.0)),
                    ]),
                    u.record(&[
                        ("name", u.text("skills_02")),
                        ("id", Number(1.0)),
                        ("index", Number(1.0)),
                        ("icon", Number(2.0)),
                    ]),
                    u.record(&[
                        ("name", u.text("skills_03")),
                        ("id", Number(2.0)),
                        ("index", Number(2.0)),
                        ("icon", Number(3.0)),
                    ]),
                    u.record(&[
                        ("name", u.text("skills_04")),
                        ("id", Number(3.0)),
                        ("index", Number(3.0)),
                        ("icon", Number(4.0)),
                    ]),
                    u.record(&[
                        ("name", u.text("skills_05")),
                        ("id", Number(4.0)),
                        ("index", Number(4.0)),
                        ("icon", Number(5.0)),
                    ]),
                ])],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_skillContainer")?])?;
        u.send(this, "makeBuildBar", &[])?;
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            u.get(this, "btn_reroll")?,
            "data",
            u.record(&[("name", value)]),
        )?;
        u.set(
            u.get(this, "btn_set")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("confirm")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "btn_cancel")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cancel")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.send(this, "drawBuildTabs", &[])?;
        u.send(this, "drawSetPoints", &[])?;
        Ok(Undefined)
    }

    fn make_build_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut button: Value;
        let mut face: Value;

        if u.truth(u.get(this, "_others")?) {
            return Ok(Undefined);
        }
        let tab = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SkillBranchTabCh")])?,
            u.class("Class")?,
        );
        let w = Number(u.number(u.path(this, &["skillsTabPage", "buttonWidth"])?));
        u.set(this, "buildBar", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "buildBar")?,
            "x",
            u.path(this, &["skillsTabPage", "x"])?,
        )?;
        u.set(
            u.get(this, "buildBar")?,
            "y",
            u.path(this, &["skillsTabPage", "y"])?,
        )?;
        {
            let target_obj = u.get(this, "selectedTabGlow")?;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number(
                        (u.number(u.get(u.class("survarium.char.CharWindow")?, "TABS_ROW_Y")?))
                            - (u.number(u.path(this, &["skillsTabPage", "y"])?)),
                    ),
                ),
            )?
        };
        u.set(
            u.get(this, "skillsTabPage")?,
            "y",
            u.get(u.class("survarium.char.CharWindow")?, "TABS_ROW_Y")?,
        )?;
        let pane = u.construct(
            u.class("Bitmap")?,
            &[u.construct(u.path(this, &["tab_panel", "png"])?, &[])?],
        )?;
        u.set(pane, "name", u.text("tabsPane"))?;
        u.set(
            pane,
            "x",
            u.plus(
                u.path(this, &["skillsTabPage", "x"])?,
                u.get(u.class("survarium.char.CharWindow")?, "PANE_X")?,
            ),
        )?;
        u.set(
            pane,
            "y",
            u.plus(
                u.get(u.class("survarium.char.CharWindow")?, "TABS_ROW_Y")?,
                u.get(u.class("survarium.char.CharWindow")?, "PANE_Y")?,
            ),
        )?;
        u.send(
            this,
            "addChildAt",
            &[
                pane,
                u.send(this, "getChildIndex", &[u.get(this, "skillsTabPage")?])?,
            ],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, Number(5.0), Comparison::Less) {
            u.iteration()?;
            button = u.cast(
                u.construct(tab, &[])?,
                u.class("scaleform.clik.controls.Button")?,
            );
            u.set(button, "name", u.string(i))?;
            u.set(button, "x", Number((u.number(i)) * (u.number(w))))?;
            u.set(button, "width", w)?;
            u.set(
                button,
                "data",
                u.record(&[("name", u.text("")), ("icon", Number(1.0))]),
            )?;
            u.send(
                button,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onBuildClick")?,
                ],
            )?;
            u.send(u.get(this, "buildBar")?, "addChild", &[button])?;
            u.send(u.get(this, "_buildButtons")?, "push", &[button])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);
        while u.compare(i, Number(5.0), Comparison::Less) {
            u.iteration()?;
            face = u.construct(u.class("Sprite")?, &[])?;
            u.set(face, "name", u.plus(u.text("buildFace"), i))?;
            u.set(face, "x", Number((u.number(i)) * (u.number(w))))?;
            u.set(face, "mouseEnabled", Flag(false))?;
            u.set(face, "mouseChildren", Flag(false))?;
            u.send(u.get(this, "buildBar")?, "addChild", &[face])?;
            u.send(u.get(this, "_buildFaces")?, "push", &[face])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "addChild", &[u.get(this, "buildBar")?])?;
        let glow = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SelectedTabGlow")])?,
            u.class("Class")?,
        );
        u.set(
            this,
            "_buildGlow",
            u.cast(u.construct(glow, &[])?, u.class("MovieClip")?),
        )?;
        u.set(u.get(this, "_buildGlow")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "_buildGlow")?, "mouseChildren", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_buildGlow")?])?;
        u.send(this, "makeSetCounter", &[])?;
        u.send(
            this,
            "makeRoomForBuilds",
            &[u.add(&[
                u.get(u.class("survarium.char.CharWindow")?, "TABS_ROW_Y")?,
                u.path(this, &["skillsTabPage", "height"])?,
                u.get(u.class("survarium.char.CharWindow")?, "ROW_GAP")?,
            ])],
        )?;
        u.set(
            u.class("survarium.char.SkillBuilds")?,
            "changed",
            u.get(this, "onBuildsChanged")?,
        )?;
        u.send(this, "drawBuildTabs", &[])?;
        Ok(Undefined)
    }

    fn make_room_for_builds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let top = Number(u.number(Value::arg(args, 0)));

        let mut child: Value;
        let mut at: Value;
        let floor = Number(
            (u.number(u.get(u.send(u.get(this, "btn_set")?, "getBounds", &[this])?, "y")?))
                - (u.number(u.get(u.class("survarium.char.CharWindow")?, "ROW_GAP")?)),
        );
        u.set(
            this,
            "_treeY",
            u.plus(
                top,
                u.get(u.class("survarium.char.CharWindow")?, "RENDERER_TOP")?,
            ),
        )?;
        u.set(
            this,
            "_stepV",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(135.0),
                    u.send(
                        u.class("Math")?,
                        "floor",
                        &[Number(
                            (((u.number(floor)) - (u.number(top)))
                                - (u.number(
                                    u.get(u.class("survarium.char.CharWindow")?, "RENDERER_H")?,
                                )))
                                / (4.0),
                        )],
                    )?,
                ],
            )?,
        )?;
        {
            let target_obj = u.get(this, "btn_reroll")?;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number(
                        (u.number(top))
                            - (u.number(u.get(
                                u.send(u.get(this, "btn_reroll")?, "getBounds", &[this])?,
                                "y",
                            )?)),
                    ),
                ),
            )?
        };
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(this, "getChildAt", &[i])?;
            at = u.send(child, "getBounds", &[this])?;
            if (u.compare(
                u.get(at, "x")?,
                u.get(
                    u.send(u.get(this, "btn_reroll")?, "getBounds", &[this])?,
                    "right",
                )?,
                Comparison::Greater,
            )) && (u.compare(
                u.get(at, "height")?,
                Number(((u.number(floor)) - (u.number(top))) / (2.0)),
                Comparison::Greater,
            )) {
                {
                    let target_obj = child;
                    u.set(
                        target_obj,
                        "scaleY",
                        Number(
                            (u.number(u.get(target_obj, "scaleY")?))
                                * (((u.number(u.get(at, "bottom")?)) - (u.number(top)))
                                    / (u.number(u.get(at, "height")?))),
                        ),
                    )?
                };
                {
                    let target_obj = child;
                    u.set(
                        target_obj,
                        "y",
                        u.plus(
                            u.get(target_obj, "y")?,
                            Number(
                                (u.number(top))
                                    - (u.number(u.get(u.send(child, "getBounds", &[this])?, "y")?)),
                            ),
                        ),
                    )?
                };
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn build_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(f64::from(u.int(Value::arg(args, 0))));
        let color = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let format = u.send(u.get(this, "point_available")?, "getTextFormat", &[])?;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(
            field,
            "defaultTextFormat",
            u.construct(
                u.class("TextFormat")?,
                &[u.get(format, "font")?, size, color, u.get(format, "bold")?],
            )?,
        )?;
        u.set(
            field,
            "embedFonts",
            u.path(this, &["point_available", "embedFonts"])?,
        )?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        Ok(field)
    }

    fn draw_build_tabs(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut button: Value;
        let mut face: Value;
        let mut lit: Value;
        let mut icon: Value;
        let mut number: Value;
        let mut spent: Value;

        if (u.get(this, "buildBar")?.missing()) || (u.truth(u.get(this, "_others")?)) {
            return Ok(Undefined);
        }
        let shown = Number(f64::from(u.int(u.send(
            u.class("survarium.char.SkillBuilds")?,
            "shown",
            &[],
        )?)));
        let w = Number(u.number(u.path(this, &["skillsTabPage", "buttonWidth"])?));
        let h = Number(u.number(u.path(this, &["skillsTabPage", "height"])?));
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_buildButtons", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            button = u.at(u.get(this, "_buildButtons")?, i)?;
            u.set(
                button,
                "enabled",
                u.get(u.class("survarium.char.SkillBuilds")?, "known")?,
            )?;
            u.set(button, "selected", {
                let test = u.get(u.class("survarium.char.SkillBuilds")?, "known")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(i, shown))
                }
            })?;
            if (u.truth(u.send(button, "hasOwnProperty", &[u.text("icon")])?))
                && (!u.at(button, u.text("icon"))?.missing())
            {
                u.set(u.at(button, u.text("icon"))?, "visible", Flag(false))?;
            }
            face = u.at(u.get(this, "_buildFaces")?, i)?;

            while u.compare(
                u.get(face, "numChildren")?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                u.send(face, "removeChildAt", &[Number(0.0)])?;
            }
            lit = Flag(u.truth(u.get(button, "selected")?));
            icon = u.send(
                u.class("survarium.char.SkillBuilds")?,
                "buildIcon",
                &[
                    i,
                    u.get(u.class("survarium.char.CharWindow")?, "BUILD_ICON")?,
                ],
            )?;
            if !icon.missing() {
                u.set(icon, "x", Number((u.number(w)) / (2.0)))?;
                u.set(icon, "y", Number((u.number(h)) / (2.0)))?;
                u.set(
                    icon,
                    "alpha",
                    if u.truth(lit) {
                        Number(1.0)
                    } else {
                        Number(0.7)
                    },
                )?;
                u.send(face, "addChild", &[icon])?;
                number = u.send(
                    this,
                    "buildText",
                    &[
                        Number(14.0),
                        if u.truth(lit) {
                            Number(16777215.0)
                        } else {
                            Number(9675695.0)
                        },
                    ],
                )?;
                u.set(number, "text", u.string(u.plus(i, Number(1.0))))?;
                u.set(number, "x", Number(8.0))?;
                u.set(number, "y", Number(4.0))?;
            } else {
                number = u.send(
                    this,
                    "buildText",
                    &[
                        Number(22.0),
                        if u.truth(lit) {
                            Number(16777215.0)
                        } else {
                            Number(9675695.0)
                        },
                    ],
                )?;
                u.set(number, "text", u.string(u.plus(i, Number(1.0))))?;
                u.set(
                    number,
                    "x",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            ((u.number(w)) - (u.number(u.get(number, "width")?))) / (2.0),
                        )],
                    )?,
                )?;
                u.set(
                    number,
                    "y",
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            ((u.number(h)) - (u.number(u.get(number, "height")?))) / (2.0),
                        )],
                    )?,
                )?;
            }
            u.send(face, "addChild", &[number])?;
            spent = Number(f64::from(u.int(u.send(
                u.class("survarium.char.SkillBuilds")?,
                "spent",
                &[i],
            )?)));
            u.set(
                u.get(button, "data")?,
                "name",
                u.send(
                    u.send(
                        u.send(
                            u.send(
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("st_srp_skill_build_tip")],
                                )?,
                                "split",
                                &[u.text("%1$s")],
                            )?,
                            "join",
                            &[u.string(u.plus(i, Number(1.0)))],
                        )?,
                        "split",
                        &[u.text("%2$s")],
                    )?,
                    "join",
                    &[u.string(spent)],
                )?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let at = u.at(u.get(this, "_buildButtons")?, shown)?;
        u.set(
            u.get(this, "_buildGlow")?,
            "visible",
            u.get(u.class("survarium.char.SkillBuilds")?, "known")?,
        )?;
        u.set(u.get(this, "_buildGlow")?, "width", Number(214.0))?;
        u.set(
            u.get(this, "_buildGlow")?,
            "x",
            Number((u.number(u.plus(u.path(this, &["buildBar", "x"])?, u.get(at, "x")?))) - (50.0)),
        )?;
        u.set(
            u.get(this, "_buildGlow")?,
            "y",
            Number(
                (u.number(u.path(this, &["buildBar", "y"])?))
                    - ((u.number(u.path(this, &["skillsTabPage", "y"])?))
                        - (u.number(u.path(this, &["selectedTabGlow", "y"])?))),
            ),
        )?;
        Ok(Undefined)
    }

    fn on_build_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let build = Number(f64::from(u.int(Number(f64::from(u.int(u.get(
            u.cast(u.get(e, "currentTarget")?, u.class("DisplayObject")?),
            "name",
        )?))))));
        let ex = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
        let right = Flag(u.truth({
            let test = Flag(!ex.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(ex, "buttonIdx")?, Number(1.0)))
            }
        }));
        if !(u.truth(u.get(u.class("survarium.char.SkillBuilds")?, "known")?)) {
            return Ok(Undefined);
        }
        if (u.truth(right))
            || (u.equals(
                build,
                u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?,
            ))
        {
            u.send(this, "openPicker", &[build])?;
            return Ok(Undefined);
        }
        u.send(this, "chooseBuild", &[build])?;
        Ok(Undefined)
    }

    fn open_picker(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut id: Value;
        let mut prop: Value;
        let mut branch: Value;

        let mut c: Value;
        let mut skill: Value;
        let mut icon: Value;
        let mut cell: Value;

        u.send(this, "closePicker", &[])?;
        if u.truth(u.get(this, "_others")?) {
            return Ok(Undefined);
        }
        let rows = u.list(&[]);
        {
            let iteration_values = u.get(this, "_skillsPropDict")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                prop = u.at(u.get(this, "_skillsPropDict")?, id)?;
                branch = Number(f64::from(u.int(if u.get(prop, "branch")?.missing() {
                    Number((f64::from(u.int(Number((f64::from(u.int(id))) / (100.0))))) - (1.0))
                } else {
                    Number(f64::from(u.int(u.get(prop, "branch")?)))
                })));
                if u.compare(branch, Number(0.0), Comparison::Less) {
                    continue;
                }

                while u.compare(u.get(rows, "length")?, branch, Comparison::LessEqual) {
                    u.iteration()?;
                    u.send(rows, "push", &[u.list(&[])])?;
                }
                u.send(u.at(rows, branch)?, "push", &[Number(f64::from(u.int(id)))])?;
            }
        }
        let view = u.construct(u.class("Sprite")?, &[])?;
        let columns = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "floor",
            &[Number(
                (((5.0) * (u.number(u.path(this, &["skillsTabPage", "buttonWidth"])?)))
                    - ((2.0)
                        * (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_PAD")?))))
                    / (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?)),
            )],
        )?)));
        let mut widest = Number(0.0);
        let mut r = Number(0.0);
        while u.compare(r, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(u.at(rows, r)?, "sort", &[u.get(this, "treeOrder")?])?;
            widest = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "max",
                &[
                    widest,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[columns, u.get(u.at(rows, r)?, "length")?],
                    )?,
                ],
            )?)));
            r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
        }
        let picked = Number(f64::from(u.int(u.send(
            u.class("survarium.char.SkillBuilds")?,
            "icon",
            &[build],
        )?)));
        let mut used = Number(0.0);
        r = Number(0.0);
        while u.compare(r, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(rows, r)?, "length")?, Number(0.0)) {
                r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
                continue;
            }
            c = Number(0.0);
            {
                let iteration_values = u.at(rows, r)?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    skill = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                    if u.equals(c, columns) {
                        c = Number(0.0);
                        used = Number(f64::from(u.int(Number((u.number(used)) + 1.0))));
                    }
                    icon = u.send(
                        u.class("survarium.char.SkillBuilds")?,
                        "skillIcon",
                        &[
                            skill,
                            Number(
                                (u.number(
                                    u.get(u.class("survarium.char.CharWindow")?, "BUILD_ICON")?,
                                )) - (6.0),
                            ),
                        ],
                    )?;
                    if icon.missing() {
                        continue;
                    }
                    cell = u.construct(u.class("Sprite")?, &[])?;
                    u.set(cell, "name", u.string(skill))?;
                    u.set(cell, "buttonMode", Flag(true))?;
                    u.set(cell, "mouseChildren", Flag(false))?;
                    u.set(
                        cell,
                        "x",
                        u.plus(
                            u.get(u.class("survarium.char.CharWindow")?, "PICK_PAD")?,
                            Number(
                                (u.number(c))
                                    * (u.number(u.get(
                                        u.class("survarium.char.CharWindow")?,
                                        "PICK_CELL",
                                    )?)),
                            ),
                        ),
                    )?;
                    u.set(
                        cell,
                        "y",
                        u.plus(
                            u.get(u.class("survarium.char.CharWindow")?, "PICK_PAD")?,
                            Number(
                                (u.number(used))
                                    * (u.number(u.get(
                                        u.class("survarium.char.CharWindow")?,
                                        "PICK_CELL",
                                    )?)),
                            ),
                        ),
                    )?;
                    u.set(
                        icon,
                        "x",
                        u.set(
                            icon,
                            "y",
                            Number(
                                (u.number(
                                    u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?,
                                )) / (2.0),
                            ),
                        )?,
                    )?;
                    u.send(cell, "addChild", &[icon])?;
                    u.send(
                        this,
                        "drawPickCell",
                        &[cell, Flag(u.equals(skill, picked)), Flag(false)],
                    )?;
                    u.send(
                        cell,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                            u.get(this, "onPickOver")?,
                        ],
                    )?;
                    u.send(
                        cell,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                            u.get(this, "onPickOut")?,
                        ],
                    )?;
                    u.send(
                        cell,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "CLICK")?,
                            u.get(this, "onPick")?,
                        ],
                    )?;
                    u.send(view, "addChild", &[cell])?;
                    c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
                }
            }
            used = Number(f64::from(u.int(Number((u.number(used)) + 1.0))));
            r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
        }
        let g = u.get(view, "graphics")?;
        let vw = Number(u.number(u.plus(
            Number((u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_PAD")?)) * (2.0)),
            Number(
                (u.number(widest))
                    * (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?)),
            ),
        )));
        let vh = Number(u.number(u.plus(
            Number((u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_PAD")?)) * (2.0)),
            Number(
                (u.number(used))
                    * (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?)),
            ),
        )));
        u.send(g, "beginFill", &[Number(2039840.0), Number(0.6)])?;
        u.send(g, "drawRect", &[Number(0.0), Number(0.0), vw, vh])?;
        u.send(g, "endFill", &[])?;
        u.send(g, "beginFill", &[Number(197636.0), Number(0.97)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(vw)) - (2.0)),
                Number((u.number(vh)) - (2.0)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let button = u.at(u.get(this, "_buildButtons")?, build)?;
        u.set(
            view,
            "x",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.path(this, &["buildBar", "x"])?,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.plus(u.path(this, &["buildBar", "x"])?, u.get(button, "x")?),
                            Number(
                                (u.number(u.plus(
                                    u.path(this, &["buildBar", "x"])?,
                                    u.path(this, &["buildBar", "width"])?,
                                ))) - (u.number(vw)),
                            ),
                        ],
                    )?,
                ],
            )?,
        )?;
        u.set(
            view,
            "y",
            u.add(&[
                u.path(this, &["buildBar", "y"])?,
                u.path(this, &["skillsTabPage", "height"])?,
                Number(2.0),
            ]),
        )?;
        u.send(this, "addChild", &[view])?;
        u.set(
            this,
            "_picker",
            u.record(&[("view", view), ("build", build)]),
        )?;
        u.send(
            u.class("survarium.controls.Transient")?,
            "open",
            &[view, button, u.get(this, "closePicker")?],
        )?;
        Ok(Undefined)
    }

    fn tree_order(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let a = Number(f64::from(u.int(Value::arg(args, 0))));
        let b = Number(f64::from(u.int(Value::arg(args, 1))));

        let pa = u.at(u.get(this, "_skillsPropDict")?, a)?;
        let pb = u.at(u.get(this, "_skillsPropDict")?, b)?;
        let mut by = Number(f64::from(u.int(Number(
            (f64::from(u.int(u.get(pa, "row")?))) - (f64::from(u.int(u.get(pb, "row")?))),
        ))));
        if u.equals(by, Number(0.0)) {
            by = Number(f64::from(u.int(Number(
                (f64::from(u.int(u.get(pa, "column")?))) - (f64::from(u.int(u.get(pb, "column")?))),
            ))));
        }
        Ok(Number(f64::from(u.int(if !u.equals(by, Number(0.0)) {
            by
        } else {
            Number((u.number(a)) - (u.number(b)))
        }))))
    }

    fn draw_pick_cell(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let cell = Value::arg(args, 0);
        let chosen = Flag(u.truth(Value::arg(args, 1)));
        let over = Flag(u.truth(Value::arg(args, 2)));

        let g = u.get(cell, "graphics")?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                Number(16777215.0),
                if u.truth(over) {
                    Number(0.08)
                } else {
                    Number(0.01)
                },
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?,
                u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        if u.truth(chosen) {
            u.send(g, "beginFill", &[Number(14722638.0), Number(1.0)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?))
                            - (1.0),
                    ),
                    u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(1.0),
                    Number(1.0),
                    Number(
                        (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?))
                            - (2.0),
                    ),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(
                        (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?))
                            - (1.0),
                    ),
                    Number(1.0),
                    Number(1.0),
                    Number(
                        (u.number(u.get(u.class("survarium.char.CharWindow")?, "PICK_CELL")?))
                            - (2.0),
                    ),
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        Ok(Undefined)
    }

    fn on_pick_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let cell = u.cast(u.get(e, "currentTarget")?, u.class("Sprite")?);
        u.send(
            this,
            "drawPickCell",
            &[
                cell,
                {
                    let test = Flag(!u.get(this, "_picker")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(
                            Number(f64::from(u.int(u.get(cell, "name")?))),
                            u.send(
                                u.class("survarium.char.SkillBuilds")?,
                                "icon",
                                &[Number(f64::from(
                                    u.int(u.path(this, &["_picker", "build"])?),
                                ))],
                            )?,
                        ))
                    }
                },
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_pick_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let cell = u.cast(u.get(e, "currentTarget")?, u.class("Sprite")?);
        u.send(
            this,
            "drawPickCell",
            &[
                cell,
                {
                    let test = Flag(!u.get(this, "_picker")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(
                            Number(f64::from(u.int(u.get(cell, "name")?))),
                            u.send(
                                u.class("survarium.char.SkillBuilds")?,
                                "icon",
                                &[Number(f64::from(
                                    u.int(u.path(this, &["_picker", "build"])?),
                                ))],
                            )?,
                        ))
                    }
                },
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if u.get(this, "_picker")?.missing() {
            return Ok(Undefined);
        }
        let build = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_picker", "build"])?),
        )))));
        let skill = Number(f64::from(u.int(Number(f64::from(u.int(u.get(
            u.cast(u.get(e, "currentTarget")?, u.class("DisplayObject")?),
            "name",
        )?))))));
        u.send(this, "closePicker", &[])?;
        u.send(
            u.class("survarium.char.SkillBuilds")?,
            "pickIcon",
            &[
                build,
                if u.equals(
                    skill,
                    u.send(u.class("survarium.char.SkillBuilds")?, "icon", &[build])?,
                ) {
                    Number(0.0)
                } else {
                    skill
                },
            ],
        )?;
        u.send(this, "drawBuildTabs", &[])?;
        Ok(Undefined)
    }

    fn get_picker_view(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if !u.get(this, "_picker")?.missing() {
            u.path(this, &["_picker", "view"])?
        } else {
            Null
        })
    }

    fn close_picker(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_picker")?.missing() {
            return Ok(Undefined);
        }
        let view = u.path(this, &["_picker", "view"])?;
        u.set(this, "_picker", Null)?;
        u.send(u.class("survarium.controls.Transient")?, "closed", &[view])?;
        if !u.get(view, "parent")?.missing() {
            u.send(u.get(view, "parent")?, "removeChild", &[view])?;
        }
        Ok(Undefined)
    }

    fn choose_build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));

        if ((u.truth(u.get(this, "_others")?))
            || (!(u.truth(u.get(u.class("survarium.char.SkillBuilds")?, "known")?))))
            || (u.equals(
                build,
                u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?,
            ))
        {
            return Ok(Undefined);
        }
        if u.truth(u.path(this, &["btn_cancel", "enabled"])?) {
            u.send(this, "cancelChanges", &[Null])?;
        }
        let level = Number(f64::from(u.int(u.send(this, "confirmedLevel", &[])?)));
        if u.truth(u.send(u.class("survarium.char.SkillBuilds")?, "choose", &[build])?) {
            u.send(this, "showBuildRanks", &[build, level])?;
        }
        u.send(this, "drawBuildTabs", &[])?;
        Ok(Undefined)
    }

    fn confirmed_level(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut skill_data: Value;
        if (u.get(this, "_data")?.missing())
            || (u.path(this, &["_data", "points_available"])?.missing())
        {
            return Ok(Number(f64::from(u.int(Number(-1.0)))));
        }
        let mut level = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_data", "points_available"])?),
        )))));
        {
            let iteration_values = u.get(this, "_skillsArray")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skill_data = u.at(iteration_values, key_of)?;
                level = Number(f64::from(u.int(u.plus(
                    level,
                    Number(
                        (f64::from(u.int(u.get(skill_data, "value")?)))
                            - (f64::from(u.int(u.get(skill_data, "setValue")?))),
                    ),
                ))));
            }
        }
        Ok(Number(f64::from(u.int(level))))
    }

    fn show_build_ranks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        let level = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut skill_data: Value;
        let mut prop: Value;
        let mut tab: Value;

        let held = u.send(u.class("survarium.char.SkillBuilds")?, "ranks", &[build])?;
        let mut spent = Number(0.0);
        let branches = u.list(&[
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
        ]);
        {
            let iteration_values = u.get(this, "_skillsArray")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skill_data = u.at(iteration_values, key_of)?;
                prop = u.at(u.get(this, "_skillsPropDict")?, u.get(skill_data, "id")?)?;
                tab = Number(f64::from(u.int(
                    if (prop.missing()) || (u.get(prop, "branch")?.missing()) {
                        Number(
                            (f64::from(
                                u.int(Number((u.number(u.get(skill_data, "id")?)) / (100.0))),
                            )) - (1.0),
                        )
                    } else {
                        Number(f64::from(u.int(u.get(prop, "branch")?)))
                    },
                )));
                spent = Number(f64::from(u.int(u.plus(
                    spent,
                    Number(f64::from(
                        u.int(u.at(held, u.string(u.get(skill_data, "id")?))?),
                    )),
                ))));
                u.send(
                    this,
                    "takeRanks",
                    &[
                        skill_data,
                        Number(f64::from(
                            u.int(u.at(held, u.string(u.get(skill_data, "id")?))?),
                        )),
                        u.send(
                            this,
                            "shownSetRank",
                            &[build, u.get(skill_data, "id")?, tab],
                        )?,
                        tab,
                    ],
                )?;
                if (u.compare(tab, Number(0.0), Comparison::GreaterEqual))
                    && (u.compare(tab, u.get(branches, "length")?, Comparison::Less))
                {
                    {
                        let target_obj = branches;
                        let key_at = tab;
                        u.put(
                            target_obj,
                            key_at,
                            u.plus(u.at(target_obj, key_at)?, u.get(skill_data, "value")?),
                        )?
                    };
                }
            }
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_skillsProgressArray", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if (!u.at(u.get(this, "_skillsProgressArray")?, i)?.missing())
                && (u.compare(i, u.get(branches, "length")?, Comparison::Less))
            {
                u.set(
                    u.at(u.get(this, "_skillsProgressArray")?, i)?,
                    "points",
                    u.at(branches, i)?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.compare(level, Number(0.0), Comparison::GreaterEqual) {
            u.set(
                u.get(this, "_data")?,
                "points_available",
                Number((u.number(level)) - (u.number(spent))),
            )?;
            u.send(
                this,
                "setPoints",
                &[Number((u.number(level)) - (u.number(spent)))],
            )?;
        }
        u.send(
            this,
            "fillSkillsList",
            &[u.get(this, "_activeSkillBranch")?],
        )?;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn on_builds_changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let redraw = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(u.get(this, "_others")?) {
            return Ok(Undefined);
        }
        if u.truth(redraw) {
            if u.truth(u.path(this, &["btn_cancel", "enabled"])?) {
                u.send(this, "cancelChanges", &[Null])?;
            }
            u.send(
                this,
                "showBuildRanks",
                &[
                    u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?,
                    u.send(this, "confirmedLevel", &[])?,
                ],
            )?;
        } else if (!(u.truth(u.path(this, &["btn_cancel", "enabled"])?)))
            && (!u.get(this, "_skillList")?.missing())
        {
            u.send(
                this,
                "showBuildRanks",
                &[
                    u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?,
                    u.send(this, "confirmedLevel", &[])?,
                ],
            )?;
        }
        u.send(this, "drawBuildTabs", &[])?;
        Ok(Undefined)
    }

    fn take_ranks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill_data = Value::arg(args, 0);
        let own = Number(f64::from(u.int(Value::arg(args, 1))));
        let set = Number(f64::from(u.int(Value::arg(args, 2))));
        let tab = Number(f64::from(u.int(Value::arg(args, 3))));

        u.set(skill_data, "setValue", set)?;
        u.set(skill_data, "newSetValue", set)?;
        u.set(skill_data, "newOwn", own)?;
        u.set(skill_data, "value", u.plus(own, set))?;
        u.set(skill_data, "newValue", u.plus(own, set))?;
        let pool = if u.truth(u.get(this, "_others")?) {
            Null
        } else {
            u.send(
                u.class("survarium.char.SkillBuilds")?,
                "pool",
                &[u.plus(tab, Number(1.0))],
            )?
        };
        u.set(
            skill_data,
            "setTip",
            if !pool.missing() {
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.get(pool, "set")?],
                    )?,
                    u.text(": "),
                    u.send(
                        u.send(
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("st_srp_set_points_tip")],
                            )?,
                            "split",
                            &[u.text("%s")],
                        )?,
                        "join",
                        &[u.send(u.class("survarium.char.CharWindow")?, "kitsText", &[pool])?],
                    )?,
                ])
            } else {
                Null
            },
        )?;
        Ok(Undefined)
    }

    fn shown_set_rank(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        let id = Number(f64::from(u.int(Value::arg(args, 1))));
        let tab = Number(f64::from(u.int(Value::arg(args, 2))));
        Ok(Number(f64::from(
            u.int(
                if (!(u.truth(u.get(this, "_others")?)))
                    && (!u
                        .send(
                            u.class("survarium.char.SkillBuilds")?,
                            "pool",
                            &[u.plus(tab, Number(1.0))],
                        )?
                        .missing())
                {
                    Number(f64::from(u.int(u.at(
                        u.send(u.class("survarium.char.SkillBuilds")?, "setRanks", &[build])?,
                        u.string(id),
                    )?)))
                } else {
                    Number(0.0)
                },
            ),
        )))
    }

    fn open_pool(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if (u.truth(u.get(this, "_others")?))
                || (u.compare(
                    u.get(this, "_activeSkillBranch")?,
                    Number(0.0),
                    Comparison::Less,
                ))
            {
                Null
            } else {
                u.send(
                    u.class("survarium.char.SkillBuilds")?,
                    "pool",
                    &[u.plus(u.get(this, "_activeSkillBranch")?, Number(1.0))],
                )?
            },
        )
    }

    fn set_points_left(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut skill_data: Value;
        let pool = u.send(this, "openPool", &[])?;
        if (pool.missing()) || (u.get(this, "_skillList")?.missing()) {
            return Ok(Number(0.0));
        }
        let mut spent = Number(0.0);
        {
            let iteration_values = u.at(
                u.get(this, "_skillList")?,
                u.get(this, "_activeSkillBranch")?,
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skill_data = u.at(iteration_values, key_of)?;
                spent = Number(f64::from(u.int(u.plus(
                    spent,
                    Number(f64::from(u.int(u.get(skill_data, "newSetValue")?))),
                ))));
            }
        }
        Ok(Number(f64::from(u.int(Number(
            (f64::from(u.int(u.get(pool, "points")?))) - (u.number(spent)),
        )))))
    }

    fn settle_point(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill_data = Value::arg(args, 0);

        let back: Value;
        let change = Number(f64::from(u.int(Number(
            ((f64::from(u.int(u.get(skill_data, "newValue")?)))
                - (f64::from(u.int(u.get(skill_data, "newOwn")?))))
                - (f64::from(u.int(u.get(skill_data, "newSetValue")?))),
        ))));
        if u.compare(change, Number(0.0), Comparison::Greater) {
            if u.compare(
                u.get(this, "points_aviable")?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.set(
                    skill_data,
                    "newOwn",
                    u.plus(
                        Number(f64::from(u.int(u.get(skill_data, "newOwn")?))),
                        change,
                    ),
                )?;
            } else {
                u.set(
                    skill_data,
                    "newSetValue",
                    u.plus(
                        Number(f64::from(u.int(u.get(skill_data, "newSetValue")?))),
                        change,
                    ),
                )?;
            }
        } else if u.compare(change, Number(0.0), Comparison::Less) {
            back = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(-(u.number(change))),
                    Number(f64::from(u.int(u.get(skill_data, "newSetValue")?))),
                ],
            )?)));
            u.set(
                skill_data,
                "newSetValue",
                Number((f64::from(u.int(u.get(skill_data, "newSetValue")?))) - (u.number(back))),
            )?;
            u.set(
                skill_data,
                "newOwn",
                u.add(&[
                    Number(f64::from(u.int(u.get(skill_data, "newOwn")?))),
                    change,
                    back,
                ]),
            )?;
        }
        Ok(Undefined)
    }

    fn kits_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let pool = Value::arg(args, 0);

        let kits = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(pool, "kits")?)))),
        ));
        if u.equals(Number(f64::from(u.int(kits) & 7_i32)), Number(7.0)) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_set_points_all_kits")],
                )?,
                Kind::String,
            ));
        }
        let numbers = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(k, Number(3.0), Comparison::Less) {
            u.iteration()?;
            if u.truth(Number(f64::from(
                u.int(kits) & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(k) as u32)))),
            ))) {
                u.send(numbers, "push", &[u.string(u.plus(k, Number(1.0)))])?;
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(u.coerce(
            u.send(
                u.send(
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_set_points_kits")],
                    )?,
                    "split",
                    &[u.text("%s")],
                )?,
                "join",
                &[u.send(numbers, "join", &[u.text(", ")])?],
            )?,
            Kind::String,
        ))
    }

    fn make_set_counter(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_stockValueX",
            u.path(this, &["point_available_value", "x"])?,
        )?;
        u.set(
            this,
            "_stockLabelX",
            u.path(this, &["point_available", "x"])?,
        )?;
        u.set(
            this,
            "_setValue",
            u.send(
                this,
                "counterField",
                &[
                    u.get(this, "point_available_value")?,
                    u.text("setPointsValue"),
                    Number(6061383.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "_setLabel",
            u.send(
                this,
                "counterField",
                &[
                    u.get(this, "point_available")?,
                    u.text("setPointsLabel"),
                    Number(f64::from(u.int(u.get(
                        u.send(u.get(this, "point_available")?, "getTextFormat", &[])?,
                        "color",
                    )?) as u32)),
                ],
            )?,
        )?;
        u.set(this, "_setRule", u.construct(u.class("Shape")?, &[])?)?;
        u.set(u.get(this, "_setRule")?, "name", u.text("setPointsRule"))?;
        u.set(u.get(this, "_setRule")?, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_setRule")?])?;
        u.set(
            this,
            "_setTip",
            u.construct(u.class("survarium.player.ReasonsTip")?, &[])?,
        )?;
        u.set(u.get(this, "_setTip")?, "name", u.text("setPointsTip"))?;
        u.set(u.get(this, "_setTip")?, "focusable", Flag(false))?;
        u.set(u.get(this, "_setTip")?, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_setTip")?])?;
        u.send(u.get(this, "_setTip")?, "validateNow", &[])?;
        u.set(
            u.get(this, "_setTip")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        Ok(Undefined)
    }

    fn counter_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stock = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let color = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let format = u.send(stock, "getTextFormat", &[])?;
        u.set(format, "color", color)?;
        u.set(format, "align", u.text("left"))?;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "name", name)?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(field, "embedFonts", u.get(stock, "embedFonts")?)?;
        u.set(field, "filters", u.get(stock, "filters")?)?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "width",
            u.plus(u.get(stock, "width")?, Number(200.0)),
        )?;
        u.set(field, "height", u.get(stock, "height")?)?;
        u.set(field, "y", u.get(stock, "y")?)?;
        u.set(field, "visible", Flag(false))?;
        u.send(this, "addChild", &[field])?;
        Ok(field)
    }

    fn draw_set_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_setValue")?.missing() {
            return Ok(Undefined);
        }
        let pool = u.send(this, "openPool", &[])?;
        u.set(
            u.get(this, "point_available_value")?,
            "x",
            u.get(this, "_stockValueX")?,
        )?;
        u.set(
            u.get(this, "point_available")?,
            "x",
            u.get(this, "_stockLabelX")?,
        )?;
        u.set(
            u.get(this, "_setValue")?,
            "visible",
            u.set(
                u.get(this, "_setLabel")?,
                "visible",
                u.set(
                    u.get(this, "_setRule")?,
                    "visible",
                    u.set(u.get(this, "_setTip")?, "visible", Flag(!pool.missing()))?,
                )?,
            )?,
        )?;
        if pool.missing() {
            u.send(u.get(this, "_setTip")?, "hideNow", &[])?;
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_setValue")?,
            "text",
            u.add(&[
                u.send(this, "setPointsLeft", &[])?,
                u.text(" / "),
                u.get(pool, "points")?,
            ]),
        )?;
        u.set(
            u.get(this, "_setLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_set_points")],
            )?,
        )?;
        let number = u.get(this, "point_available_value")?;
        let words = u.get(this, "point_available")?;
        let gap = Number(
            ((u.number(u.plus(u.get(this, "_stockLabelX")?, Number(2.0))))
                - (u.number(u.get(this, "_stockValueX")?)))
                - ((u.number(u.plus(u.get(number, "width")?, u.get(number, "textWidth")?)))
                    / (2.0)),
        );
        let left = Number(u.number(u.plus(
            u.path(this, &["skillsTabPage", "x"])?,
            u.get(u.class("survarium.char.CharWindow")?, "BAR_ORNAMENT")?,
        )));
        let right = Number(
            (u.number(u.plus(
                u.path(this, &["skillsTabPage", "x"])?,
                Number((5.0) * (u.number(u.path(this, &["skillsTabPage", "buttonWidth"])?))),
            ))) - (u.number(u.get(u.class("survarium.char.CharWindow")?, "BAR_ORNAMENT")?)),
        );
        let mut centre = Number((u.number(u.plus(left, right))) / (2.0));
        let set_width = Number(u.number(u.add(&[
            u.path(this, &["_setValue", "textWidth"])?,
            gap,
            u.path(this, &["_setLabel", "textWidth"])?,
        ])));
        centre = Number(
            (u.number(centre))
                - (u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        Number(
                            (u.number(u.add(&[
                                centre,
                                u.get(u.class("survarium.char.CharWindow")?, "SET_SPACE")?,
                                set_width,
                            ]))) - (u.number(right)),
                        ),
                    ],
                )?)),
        );
        u.set(
            words,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(centre))
                        - (u.number(u.get(u.class("survarium.char.CharWindow")?, "SET_SPACE")?)))
                        - (u.number(u.get(words, "textWidth")?)))
                        - (2.0),
                )],
            )?,
        )?;
        u.set(
            number,
            "x",
            Number(
                (u.number(u.get(words, "x")?))
                    - ((u.number(u.get(this, "_stockLabelX")?))
                        - (u.number(u.get(this, "_stockValueX")?))),
            ),
        )?;
        u.set(
            u.get(this, "_setValue")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(u.plus(
                        centre,
                        u.get(u.class("survarium.char.CharWindow")?, "SET_SPACE")?,
                    ))) - (2.0),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "_setLabel")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.add(&[
                    u.path(this, &["_setValue", "x"])?,
                    u.path(this, &["_setValue", "textWidth"])?,
                    gap,
                ])],
            )?,
        )?;
        let g = u.path(this, &["_setRule", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                Number(f64::from(
                    u.int(u.get(u.send(words, "getTextFormat", &[])?, "color")?) as u32,
                )),
                Number(0.4),
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                u.send(u.class("Math")?, "round", &[centre])?,
                u.send(
                    u.class("Math")?,
                    "round",
                    &[u.plus(
                        u.get(words, "y")?,
                        Number((u.number(u.get(words, "height")?)) * (0.27)),
                    )],
                )?,
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(u.get(words, "height")?)) * (0.5))],
                )?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let tip = u.path(this, &["_setTip", "graphics"])?;
        u.send(tip, "clear", &[])?;
        u.send(tip, "beginFill", &[Number(0.0), Number(0.01)])?;
        u.send(
            tip,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(set_width, Number(8.0)),
                u.get(number, "height")?,
            ],
        )?;
        u.send(tip, "endFill", &[])?;
        u.set(
            u.get(this, "_setTip")?,
            "x",
            Number((u.number(u.path(this, &["_setValue", "x"])?)) - (2.0)),
        )?;
        u.set(u.get(this, "_setTip")?, "y", u.get(number, "y")?)?;
        u.set(
            u.get(this, "_setTip")?,
            "tipData",
            u.record(&[(
                "name",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.get(pool, "set")?],
                    )?,
                    u.text(": "),
                    u.send(u.class("survarium.char.CharWindow")?, "kitsText", &[pool])?,
                ]),
            )]),
        )?;
        Ok(Undefined)
    }

    fn on_skill_hide_antiskills(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut i: Value;
        let mut renderer: Value;
        let mut renderer_data: Value;
        let antiskills = u.path(e, &["target", "data", "antiskills"])?;
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillRenderers", "length"])?) as u32,
        ));
        let l_antiskills = Number(f64::from(u.int(u.get(antiskills, "length")?) as u32));
        let mut j = Number(0.0);
        while u.compare(j, l_antiskills, Comparison::Less) {
            u.iteration()?;
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
                renderer_data = u.get(renderer, "data")?;
                if u.equals(u.get(renderer_data, "id")?, u.at(antiskills, j)?) {
                    u.send(renderer, "showLock", &[Flag(false)])?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_antiskills(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut renderer_data: Value;
        let mut antiskills: Value;
        let mut l_antiskills: Value;
        let mut j: Value;
        let mut renderer_to_lock: Value;
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillRenderers", "length"])?) as u32,
        ));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            renderer_data = u.get(renderer, "data")?;
            antiskills = u.get(renderer_data, "antiskills")?;
            if (u.truth(antiskills)) && (u.truth(u.get(renderer, "enabled")?)) {
                l_antiskills = Number(f64::from(u.int(u.get(antiskills, "length")?) as u32));
                j = Number(0.0);
                while u.compare(j, l_antiskills, Comparison::Less) {
                    u.iteration()?;
                    renderer_to_lock = u.send(this, "getSkillRenderer", &[u.at(antiskills, j)?])?;
                    if (u.truth(renderer_to_lock)) && (u.truth(u.get(renderer_to_lock, "enabled")?))
                    {
                        u.send(
                            renderer_to_lock,
                            "lock",
                            &[Flag(u.compare(
                                u.get(renderer_data, "newValue")?,
                                Number(0.0),
                                Comparison::Greater,
                            ))],
                        )?;
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_skill_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut renderer: Value;
        let mut renderer_data: Value;
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillRenderers", "length"])?) as u32,
        ));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            renderer_data = u.get(renderer, "data")?;
            if u.equals(u.get(renderer_data, "id")?, id) {
                return Ok(renderer);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Null)
    }

    fn on_skill_antiskills(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut i: Value;
        let mut renderer: Value;
        let mut renderer_data: Value;
        let antiskills = u.path(e, &["target", "data", "antiskills"])?;
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillRenderers", "length"])?) as u32,
        ));
        let l_antiskills = Number(f64::from(u.int(u.get(antiskills, "length")?) as u32));
        let mut j = Number(0.0);
        while u.compare(j, l_antiskills, Comparison::Less) {
            u.iteration()?;
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
                renderer_data = u.get(renderer, "data")?;
                if u.equals(u.get(renderer_data, "id")?, u.at(antiskills, j)?) {
                    u.send(renderer, "showLock", &[Flag(true)])?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn on_skill_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if u.truth(u.get(this, "_others")?) {
            return Ok(Undefined);
        }
        let changed = u.cast(u.get(e, "target")?, u.class("MovieClip")?);
        if (!changed.missing()) && (!u.get(changed, "data")?.missing()) {
            u.send(this, "settlePoint", &[u.get(changed, "data")?])?;
        }
        u.set(u.get(this, "btn_set")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(true))?;
        let branch_points = Number(f64::from(u.int(u.send(this, "getBranchPoints", &[])?)));
        let spend_points = Number(f64::from(u.int(u.send(this, "getSpendPoints", &[])?)));
        u.send(
            this,
            "setPoints",
            &[Number(
                (u.number(u.path(this, &["_data", "points_available"])?))
                    - (u.number(spend_points)),
            )],
        )?;
        u.send(this, "setSkillProgress", &[branch_points])?;
        u.send(this, "handleAntiskills", &[])?;
        u.send(this, "checkButton", &[])?;
        Ok(Undefined)
    }

    fn on_skill_take_back(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if u.truth(u.get(this, "_others")?) {
            return Ok(Undefined);
        }
        let renderer = u.cast(u.get(e, "target")?, u.class("MovieClip")?);
        let skill_data = u.get(renderer, "data")?;
        {
            let target_obj = skill_data;
            u.set(
                target_obj,
                "newValue",
                Number((u.number(u.get(target_obj, "newValue")?)) - (1.0)),
            )?
        };
        let stranded = u.send(this, "strandedSkills", &[])?;
        {
            let target_obj = skill_data;
            u.set(
                target_obj,
                "newValue",
                u.plus(u.get(target_obj, "newValue")?, Number(1.0)),
            )?
        };
        if u.compare(u.get(stranded, "length")?, Number(0.0), Comparison::Greater) {
            u.send(this, "showRefusal", &[renderer, stranded])?;
            return Ok(Undefined);
        }
        u.send(
            u.cast(renderer, u.class("survarium.interfaces.ISkillRenderer")?),
            "takeBack",
            &[],
        )?;
        Ok(Undefined)
    }

    fn stranded_skills(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut renderer_data: Value;
        let unlocked = Number(f64::from(
            u.int(u.get(u.send(this, "getBranchUnlockedLevel", &[])?, "points")?) as u32,
        ));
        let stranded = u.list(&[]);
        {
            let iteration_values = u.get(this, "_skillRenderers")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                renderer = u.at(iteration_values, key_of)?;
                renderer_data = u.get(renderer, "data")?;
                if (((u.equals(u.get(renderer, "parent")?, u.get(this, "_skillContainer")?))
                    && (u.truth(renderer_data)))
                    && (u.compare(
                        u.get(renderer_data, "newValue")?,
                        Number(0.0),
                        Comparison::Greater,
                    )))
                    && (u.compare(
                        u.get(renderer_data, "branch_points")?,
                        unlocked,
                        Comparison::Greater,
                    ))
                {
                    u.send(stranded, "push", &[renderer])?;
                }
            }
        }
        Ok(stranded)
    }

    fn show_refusal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        let stranded = Value::arg(args, 1);
        let mut held: Value;
        u.send(this, "hideRefusal", &[])?;
        {
            let iteration_values = stranded;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                held = u.at(iteration_values, key_of)?;
                u.send(held, "showLock", &[Flag(true)])?;
            }
        }
        u.set(
            this,
            "_refusal",
            u.record(&[("renderer", renderer), ("stranded", stranded)]),
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "hideRefusal")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn hide_refusal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut held: Value;
        if !(u.truth(u.get(this, "_refusal")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.path(this, &["_refusal", "renderer"])?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "hideRefusal")?,
            ],
        )?;
        {
            let iteration_values = u.path(this, &["_refusal", "stranded"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                held = u.at(iteration_values, key_of)?;
                u.send(held, "showLock", &[Flag(false)])?;
            }
        }
        u.set(this, "_refusal", Null)?;
        Ok(Undefined)
    }

    fn set_skill_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let branch_points = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut renderer: Value;
        let mut renderer_data: Value;
        u.set(
            u.get(this, "progressIndicator")?,
            "value",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    u.plus(
                        u.send(this, "indicatorPoints", &[branch_points])?,
                        Number(1.0),
                    ),
                    Number(
                        (u.number(u.path(this, &["progressIndicator", "maximum"])?))
                            - (u.number(u.get(this, "POINTS_PER_LEVEL")?)),
                    ),
                ],
            )?,
        )?;
        let unclocked_data = u.send(this, "getBranchUnlockedLevel", &[])?;
        let unlocked = Number(f64::from(u.int(u.get(unclocked_data, "points")?) as u32));
        if u.equals(u.get(unclocked_data, "lastUnlocked")?, Flag(true)) {
            u.set(
                u.get(this, "progressIndicator")?,
                "value",
                u.path(this, &["progressIndicator", "maximum"])?,
            )?;
        }
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillRenderers", "length"])?) as u32,
        ));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            renderer_data = u.get(renderer, "data")?;
            u.set(
                renderer,
                "enabled",
                Flag(u.compare(
                    u.get(renderer_data, "branch_points")?,
                    unlocked,
                    Comparison::LessEqual,
                )),
            )?;
            u.set(renderer, "unlockable", {
                let test = Flag(!(u.truth(u.get(this, "_others")?)));
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = Flag(u.compare(
                            u.get(this, "points_aviable")?,
                            Number(0.0),
                            Comparison::Greater,
                        ));
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(
                                u.send(this, "setPointsLeft", &[])?,
                                Number(0.0),
                                Comparison::Greater,
                            ))
                        }
                    }
                }
            })?;
            u.send(renderer, "invalidateData", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "drawSetPoints", &[])?;
        Ok(Undefined)
    }

    fn indicator_points(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let branch_points = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut skill_data: Value;

        let thresholds = u.list(&[]);
        {
            let iteration_values = u.at(
                u.get(this, "_skillList")?,
                u.get(this, "_activeSkillBranch")?,
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                skill_data = u.at(iteration_values, key_of)?;
                if (u.truth(skill_data))
                    && (u.compare(
                        u.get(skill_data, "branch_points")?,
                        u.get(this, "SKILL_LEVELS")?,
                        Comparison::LessEqual,
                    ))
                {
                    u.put(
                        thresholds,
                        u.get(skill_data, "level")?,
                        u.get(skill_data, "branch_points")?,
                    )?;
                }
            }
        }
        let rows = u.list(&[]);
        let mut r = Number(0.0);
        while u.compare(r, u.get(thresholds, "length")?, Comparison::Less) {
            u.iteration()?;
            if !u.at(thresholds, r)?.missing() {
                u.send(rows, "push", &[r])?;
            }
            r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
        }
        if (u.equals(u.get(rows, "length")?, Number(0.0)))
            || (u.compare(
                branch_points,
                u.at(thresholds, u.at(rows, Number(0.0))?)?,
                Comparison::Less,
            ))
        {
            return Ok(Number(u.number(branch_points)));
        }
        let mut k = Number(0.0);

        while (u.compare(
            u.plus(k, Number(1.0)),
            u.get(rows, "length")?,
            Comparison::Less,
        )) && (u.compare(
            u.at(thresholds, u.at(rows, u.plus(k, Number(1.0)))?)?,
            branch_points,
            Comparison::LessEqual,
        )) {
            u.iteration()?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let at = Number(
            (u.number(u.get(this, "POINTS_PER_LEVEL")?))
                * ((u.number(u.at(rows, k)?)) - (u.number(u.at(rows, Number(0.0))?))),
        );
        let over =
            Number((u.number(branch_points)) - (u.number(u.at(thresholds, u.at(rows, k)?)?)));
        if u.equals(u.plus(k, Number(1.0)), u.get(rows, "length")?) {
            return Ok(Number(u.number(u.plus(at, over))));
        }
        Ok(Number(u.number(u.plus(
            at,
            Number(
                (((u.number(u.get(this, "POINTS_PER_LEVEL")?))
                    * ((u.number(u.at(rows, u.plus(k, Number(1.0)))?))
                        - (u.number(u.at(rows, k)?))))
                    * (u.number(over)))
                    / ((u.number(u.at(thresholds, u.at(rows, u.plus(k, Number(1.0)))?)?))
                        - (u.number(u.at(thresholds, u.at(rows, k)?)?))),
            ),
        ))))
    }

    fn get_branch_unlocked_level(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tier_data: Value;

        let mut skill_data: Value;
        let v_current_skills = u.at(
            u.get(this, "_skillList")?,
            u.get(this, "_activeSkillBranch")?,
        )?;
        u.send(
            v_current_skills,
            "sortOn",
            &[
                u.list(&[u.text("level"), u.text("id")]),
                u.get(u.class("Array")?, "NUMERIC")?,
            ],
        )?;
        let l = Number(f64::from(u.int(u.get(v_current_skills, "length")?) as u32));
        let data = u.record(&[]);
        let mut value = Number(0.0);
        let mut points = Number(0.0);
        let mut last_unlocked = Flag(false);
        let mut last_tier = Number(0.0);
        {
            let iteration_values = v_current_skills;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tier_data = u.at(iteration_values, key_of)?;
                if (u.truth(tier_data))
                    && (u.compare(
                        u.get(tier_data, "branch_points")?,
                        u.get(this, "SKILL_LEVELS")?,
                        Comparison::LessEqual,
                    ))
                {
                    last_tier = Number(f64::from(u.int(u.send(
                        u.class("Math")?,
                        "max",
                        &[last_tier, u.get(tier_data, "branch_points")?],
                    )?) as u32));
                }
            }
        }
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            skill_data = u.at(v_current_skills, i)?;
            if (u.truth(skill_data))
                && (u.compare(
                    u.get(skill_data, "branch_points")?,
                    u.get(this, "SKILL_LEVELS")?,
                    Comparison::LessEqual,
                ))
            {
                if u.compare(
                    u.get(skill_data, "branch_points")?,
                    value,
                    Comparison::LessEqual,
                ) {
                    points = Number(f64::from(u.int(u.get(skill_data, "branch_points")?) as u32));
                    if (u.equals(u.get(skill_data, "branch_points")?, last_tier))
                        && (u.compare(
                            u.get(skill_data, "newValue")?,
                            Number(0.0),
                            Comparison::Greater,
                        ))
                    {
                        last_unlocked = Flag(true);
                    }
                } else {
                    break;
                }
                value = Number(f64::from(
                    u.int(u.plus(value, u.get(skill_data, "newValue")?)) as u32,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(data, "points", points)?;
        u.set(data, "lastUnlocked", last_unlocked)?;
        Ok(data)
    }

    fn get_spend_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut v_current_skills: Value;
        let mut l: Value;
        let mut i: Value;
        let mut skill_data: Value;
        let mut value = Number(0.0);
        let mut j = Number(0.0);
        while u.compare(
            j,
            u.path(this, &["_skillList", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            v_current_skills = u.at(u.get(this, "_skillList")?, j)?;
            if !(u.truth(v_current_skills)) {
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                continue;
            }
            l = Number(f64::from(u.int(u.get(v_current_skills, "length")?) as u32));
            i = Number(0.0);
            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                skill_data = u.at(v_current_skills, i)?;
                if u.truth(skill_data) {
                    value = Number(f64::from(u.int(u.plus(
                        value,
                        Number(
                            ((f64::from(u.int(u.get(skill_data, "newValue")?)))
                                - (f64::from(u.int(u.get(skill_data, "newSetValue")?))))
                                - ((f64::from(u.int(u.get(skill_data, "value")?)))
                                    - (f64::from(u.int(u.get(skill_data, "setValue")?)))),
                        ),
                    ))));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Number(f64::from(u.int(value))))
    }

    fn get_branch_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut skill_data: Value;
        let v_current_skills = u.at(
            u.get(this, "_skillList")?,
            u.get(this, "_activeSkillBranch")?,
        )?;
        let l = Number(f64::from(u.int(u.get(v_current_skills, "length")?) as u32));
        let mut value = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            skill_data = u.at(v_current_skills, i)?;
            if u.truth(skill_data) {
                value = Number(f64::from(
                    u.int(u.plus(value, u.get(skill_data, "newValue")?)) as u32,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Number(f64::from(u.int(value) as u32)))
    }

    fn fill_skills_properties(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut skill_data: Value;
        if !(u.truth(u.get(this, "_others")?)) {
            u.set(u.class("survarium.char.CharWindow")?, "_treeProps", value)?;
        }
        let l = Number(f64::from(u.int(u.get(value, "length")?) as u32));
        u.set(this, "_skillsArray", u.construct(u.class("Array")?, &[])?)?;
        let branch_enabled = u.construct(u.class("Object")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            skill_data = u.at(value, i)?;
            u.send(u.class("survarium.Util")?, "logObject", &[skill_data])?;
            u.put(
                u.get(this, "_skillsPropDict")?,
                u.get(skill_data, "id")?,
                skill_data,
            )?;
            u.send(
                u.class("survarium.char.SkillNames")?,
                "record",
                &[u.get(skill_data, "id")?, u.get(skill_data, "name")?],
            )?;
            u.send(
                u.class("survarium.char.SkillBuilds")?,
                "recordSkill",
                &[skill_data],
            )?;
            u.put(branch_enabled, u.get(skill_data, "branch")?, Flag(true))?;
            u.put(
                u.get(this, "_skillsArray")?,
                i,
                u.record(&[
                    ("id", u.get(skill_data, "id")?),
                    ("branch", u.get(skill_data, "branch")?),
                    ("value", Number(0.0)),
                    ("maxValue", u.get(skill_data, "max_value")?),
                    ("enabled", Flag(true)),
                    ("name", u.get(skill_data, "name")?),
                    ("description_1", u.get(skill_data, "description_1")?),
                    ("description_2", u.get(skill_data, "description_2")?),
                ]),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.truth(u.path(this, &["skillsTabPage", "dataProvider"])?) {
            i = Number(0.0);
            while u.compare(
                i,
                u.path(this, &["skillsTabPage", "dataProvider", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if (u.truth(u.get(this, "skillsTabPage")?))
                    && (u.truth(u.at(u.path(this, &["skillsTabPage", "dataProvider"])?, i)?))
                {
                    u.set(
                        u.at(u.path(this, &["skillsTabPage", "dataProvider"])?, i)?,
                        "enabled",
                        Flag(u.equals(u.at(branch_enabled, i)?, Flag(true))),
                    )?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.send(
                u.path(this, &["skillsTabPage", "dataProvider"])?,
                "invalidate",
                &[],
            )?;
        }
        u.send(this, "fillSkills", &[u.get(this, "_skillsArray")?])?;
        u.send(this, "drawBuildTabs", &[])?;
        Ok(Undefined)
    }

    fn fill_skills_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut i: Value;
        let mut j: Value;
        if !(u.truth(u.get(this, "_others")?)) {
            u.set(
                u.class("survarium.char.CharWindow")?,
                "_treeProgress",
                value,
            )?;
        }
        u.set(this, "_skillsProgressArray", value)?;
        let mut progress_data = u.at(
            u.get(this, "_skillsProgressArray")?,
            u.get(this, "_activeSkillBranch")?,
        )?;
        if u.truth(progress_data) {
            u.set(
                u.get(this, "progressIndicator")?,
                "maximum",
                u.plus(u.get(this, "SKILL_LEVELS")?, Number(1.0)),
            )?;
            u.send(this, "setSkillProgress", &[u.get(progress_data, "points")?])?;
        }
        let skills_provider = u.cast(
            u.path(this, &["skillsTabPage", "dataProvider"])?,
            u.class("scaleform.clik.data.DataProvider")?,
        );
        if u.truth(skills_provider) {
            i = Number(0.0);
            while u.compare(i, u.get(value, "length")?, Comparison::Less) {
                u.iteration()?;
                progress_data = u.at(value, i)?;
                u.send(u.class("survarium.Util")?, "logObject", &[progress_data])?;
                j = Number(0.0);
                while u.compare(j, u.get(skills_provider, "length")?, Comparison::Less) {
                    u.iteration()?;
                    if u.equals(
                        u.get(u.at(skills_provider, j)?, "id")?,
                        u.get(progress_data, "id")?,
                    ) {
                        u.set(
                            u.at(u.path(this, &["skillsTabPage", "dataProvider"])?, j)?,
                            "name",
                            u.get(progress_data, "name")?,
                        )?;
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.send(
                u.path(this, &["skillsTabPage", "dataProvider"])?,
                "invalidate",
                &[],
            )?;
        }
        Ok(Undefined)
    }

    fn fill_skills(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut skill_data: Value;
        let mut skill_prop: Value;
        let mut skill_tab: Value;
        u.set(this, "_skillsArray", value)?;
        u.set(
            this,
            "_skillList",
            u.list(&[
                u.list(&[]),
                u.list(&[]),
                u.list(&[]),
                u.list(&[]),
                u.list(&[]),
            ]),
        )?;
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillsArray", "length"])?) as u32
        ));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            skill_data = u.at(u.get(this, "_skillsArray")?, i)?;
            u.send(u.class("survarium.Util")?, "logObject", &[skill_data])?;
            if u.truth(skill_data) {
                skill_prop = u.at(u.get(this, "_skillsPropDict")?, u.get(skill_data, "id")?)?;
                if skill_prop.missing() {
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                    continue;
                }
                skill_tab = Number(f64::from(u.int(
                    if u.get(skill_prop, "branch")?.missing() {
                        Number(
                            (f64::from(
                                u.int(Number((u.number(u.get(skill_data, "id")?)) / (100.0)))
                                    as u32,
                            )) - (1.0),
                        )
                    } else {
                        u.get(skill_prop, "branch")?
                    },
                )));
                if (u.compare(skill_tab, Number(0.0), Comparison::Less))
                    || (u.compare(
                        skill_tab,
                        Number((u.number(u.path(this, &["_skillList", "length"])?)) - (1.0)),
                        Comparison::Greater,
                    ))
                {
                } else {
                    u.send(
                        this,
                        "takeRanks",
                        &[
                            skill_data,
                            Number(f64::from(u.int(u.get(skill_data, "value")?))),
                            u.send(
                                this,
                                "shownSetRank",
                                &[
                                    u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?,
                                    u.get(skill_data, "id")?,
                                    skill_tab,
                                ],
                            )?,
                            skill_tab,
                        ],
                    )?;
                    u.set(skill_data, "maxValue", u.get(skill_prop, "max_value")?)?;
                    u.set(skill_data, "name", u.get(skill_prop, "name")?)?;
                    u.set(skill_data, "branch", u.get(skill_prop, "branch")?)?;
                    u.set(
                        skill_data,
                        "description_1",
                        u.get(skill_prop, "description_1")?,
                    )?;
                    u.set(
                        skill_data,
                        "description_2",
                        u.get(skill_prop, "description_2")?,
                    )?;
                    u.set(skill_data, "icon", u.get(skill_prop, "icon")?)?;
                    u.set(skill_data, "level", u.get(skill_prop, "row")?)?;
                    u.set(skill_data, "max_value", u.get(skill_prop, "max_value")?)?;
                    u.set(skill_data, "antiskills", u.get(skill_prop, "antiskills")?)?;
                    u.set(
                        skill_data,
                        "branch_points",
                        u.get(skill_prop, "branch_points")?,
                    )?;
                    u.send(
                        u.at(u.get(this, "_skillList")?, skill_tab)?,
                        "push",
                        &[skill_data],
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.equals(
            u.path(this, &["skillsTabPage", "selectedIndex"])?,
            Number(-1.0),
        ) {
            u.set(u.get(this, "skillsTabPage")?, "selectedIndex", Number(0.0))?;
        } else {
            u.send(
                this,
                "fillSkillsList",
                &[u.get(this, "_activeSkillBranch")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_skills_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "_activeSkillBranch", u.get(e, "index")?)?;
        u.set(u.get(this, "selectedTabGlow")?, "width", Number(214.0))?;
        u.set(u.get(this, "selectedTabGlow")?, "mouseEnabled", Flag(false))?;
        u.set(
            u.get(this, "selectedTabGlow")?,
            "x",
            Number(
                (u.number(u.plus(
                    u.path(this, &["skillsTabPage", "x"])?,
                    Number(
                        (u.number(u.path(this, &["skillsTabPage", "buttonWidth"])?))
                            * (u.number(u.get(e, "index")?)),
                    ),
                ))) - (50.0),
            ),
        )?;
        u.send(
            this,
            "fillSkillsList",
            &[u.get(this, "_activeSkillBranch")?],
        )?;
        Ok(Undefined)
    }

    fn fill_skills_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut renderer: Value;

        let mut skill_data: Value;
        let mut skill_prop: Value;
        let mut skill_renderer: Value;

        if (!(u.truth(u.get(this, "_skillList")?))) || (u.equals(index, Number(-1.0))) {
            return Ok(Undefined);
        }
        u.send(this, "hideRefusal", &[])?;
        let v_current_skills = u.at(u.get(this, "_skillList")?, index)?;
        u.set(u.get(this, "_skillContainer")?, "x", Number(50.0))?;
        u.set(u.get(this, "_skillContainer")?, "y", u.get(this, "_treeY")?)?;
        let renderer_step_h = Number(f64::from(u.int(Number(120.0)) as u32));
        let renderer_step_v = Number(u.number(u.get(this, "_stepV")?));
        let l = Number(f64::from(u.int(u.get(v_current_skills, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            skill_data = u.at(v_current_skills, i)?;
            if !(u.truth(u.at(u.get(this, "_skillRenderers")?, i)?)) {
                u.put(
                    u.get(this, "_skillRenderers")?,
                    i,
                    u.construct(u.get(this, "_skillClassRenderer")?, &[])?,
                )?;
            }
            renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            if !(u.truth(u.get(renderer, "parent")?)) {
                u.send(u.get(this, "_skillContainer")?, "addChild", &[renderer])?;
            }
            skill_prop = u.at(u.get(this, "_skillsPropDict")?, u.get(skill_data, "id")?)?;
            u.set(
                renderer,
                "x",
                Number(
                    (u.number(renderer_step_h))
                        * ((u.number(u.get(skill_prop, "column")?)) - (1.0)),
                ),
            )?;
            u.set(
                renderer,
                "y",
                Number(
                    (u.number(renderer_step_v)) * ((u.number(u.get(skill_prop, "row")?)) - (1.0)),
                ),
            )?;
            skill_renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            u.set(skill_renderer, "data", skill_data)?;
            u.send(skill_renderer, "invalidateData", &[])?;
            u.send(skill_renderer, "lock", &[Flag(false)])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }

        while u.compare(
            i,
            u.path(this, &["_skillRenderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_skillRenderers")?, i)?;
            if u.truth(u.send(u.get(this, "_skillContainer")?, "contains", &[renderer])?) {
                u.send(u.get(this, "_skillContainer")?, "removeChild", &[renderer])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        _ = u.at(u.get(this, "_skillsProgressArray")?, index)?;
        let branch_points = Number(f64::from(
            u.int(u.send(this, "getBranchPoints", &[])?) as u32
        ));
        u.send(this, "setSkillProgress", &[branch_points])?;
        u.send(this, "handleAntiskills", &[])?;
        u.send(this, "checkButton", &[])?;
        Ok(Undefined)
    }

    fn lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        let mut br: Value;
        let new_alpha = Number(u.number(if u.truth(value) {
            Number(0.5)
        } else {
            Number(1.0)
        }));
        let items_enabled = Flag(!(u.truth(value)));
        u.set(u.get(this, "btn_set")?, "mouseEnabled", items_enabled)?;
        u.set(u.get(this, "btn_set")?, "alpha", new_alpha)?;
        u.set(u.get(this, "btn_cancel")?, "mouseEnabled", items_enabled)?;
        u.set(u.get(this, "btn_cancel")?, "alpha", new_alpha)?;
        u.set(u.get(this, "btn_reroll")?, "mouseEnabled", items_enabled)?;
        u.set(u.get(this, "btn_reroll")?, "alpha", new_alpha)?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, i)?;
            u.set(br, "mouseEnabled", items_enabled)?;
            u.set(br, "alpha", new_alpha)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_name_change_answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let message = u.coerce(Value::arg(args, 1), Kind::String);
        if u.truth(u.get(this, "_enterName")?) {
            if u.truth(value) {
                u.send(
                    u.get(u.class("MainScene")?, "stage")?,
                    "removeChild",
                    &[u.get(this, "_enterName")?],
                )?;
            } else {
                u.set(
                    u.path(this, &["_enterName", "textField_error"])?,
                    "text",
                    message,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn set_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let _ = u.coerce(Value::arg(args, 0), Kind::String);

        Ok(Undefined)
    }

    fn show_titul_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let v_avatarstitul_list: Value;
        let v_object_d: Value;
        let mut i: Value;
        let mut v_object: Value;
        if !(u.truth(u.path(this, &["titulList", "visible"])?)) {
            v_avatarstitul_list = u.construct(u.class("Array")?, &[])?;
            v_object_d = u.record(&[("name", u.text("нет титула"))]);
            u.send(v_avatarstitul_list, "push", &[v_object_d])?;
            i = Number(0.0);
            while u.compare(i, Number(10.0), Comparison::Less) {
                u.iteration()?;
                v_object = u.record(&[(
                    "name",
                    u.plus(u.text("Титул №"), u.send(i, "toString", &[])?),
                )]);
                u.send(v_avatarstitul_list, "push", &[v_object])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            u.send(event, "stopImmediatePropagation", &[])?;
            u.send(
                u.get(this, "titulList")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onStageClickTitul")?,
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onStageClickTitul")?,
                ],
            )?;
            u.set(u.get(this, "titulList")?, "visible", Flag(true))?;
            u.set(
                u.path(this, &["titulList", "list"])?,
                "dataProvider",
                u.construct(
                    u.class("scaleform.clik.data.DataProvider")?,
                    &[v_avatarstitul_list],
                )?,
            )?;
        } else {
            u.send(this, "hideTituls", &[])?;
        }
        Ok(Undefined)
    }

    fn show_edit_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_enterName")?)) {
            u.set(this, "_enterName", u.construct(u.class("MovieClip")?, &[])?)?;
        }
        u.send(
            u.get(u.class("MainScene")?, "stage")?,
            "addChild",
            &[u.get(this, "_enterName")?],
        )?;
        u.send(u.get(u.class("MainScene")?, "layout")?, "reset", &[])?;
        Ok(Undefined)
    }

    fn apply_char_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut k: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            k = Number(0.0);
            while u.compare(
                k,
                u.path(this, &["_startStats", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_startStats")?, k)?, "prop_id")?,
                    u.get(u.at(value, i)?, "prop_id")?,
                ) {
                    u.set(
                        u.at(u.get(this, "_startStats")?, k)?,
                        "new_value",
                        u.get(u.at(value, i)?, "prop_value")?,
                    )?;
                }
                k = Number(f64::from(u.int(Number((u.number(k)) + 1.0)) as u32));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn reset_props(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut k = Number(0.0);
        while u.compare(
            k,
            u.path(this, &["_startStats", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "_startStats")?, k)?,
                "new_value",
                u.get(u.at(u.get(this, "_startStats")?, k)?, "prop_value")?,
            )?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_props_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_propsDescriptor", value)?;
        Ok(Undefined)
    }

    fn set_characteristics(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut data: Value;
        let mut prop_description: Value;
        let mut k = Number(0.0);
        while u.compare(k, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            data = u.at(value, k)?;
            prop_description = u.send(
                u.get(this, "_propsDescriptor")?,
                "getPropertyDescription",
                &[u.get(data, "prop_id")?],
            )?;
            u.set(data, "new_value", u.get(data, "prop_value")?)?;
            if u.equals(u.get(prop_description, "direction")?, Number(1.0)) {
                u.set(
                    data,
                    "prefix",
                    if u.compare(
                        u.get(data, "prop_value")?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        u.text("+")
                    } else {
                        u.text("")
                    },
                )?;
            } else {
                u.set(data, "prefix", u.text("-"))?;
            }
            u.set(data, "name", u.get(prop_description, "prop_name")?)?;
            u.set(data, "direction", u.get(prop_description, "direction")?)?;
            if !u.get(prop_description, "postfix")?.missing() {
                u.set(data, "postfix", u.get(prop_description, "postfix")?)?;
            } else {
                u.set(data, "postfix", u.text(""))?;
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0)) as u32));
        }
        u.set(this, "_startStats", value)?;
        Ok(Undefined)
    }

    fn set_achievements(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let branch_points: Value;
        u.set(this, "_data", value)?;
        if !u.get(value, "points_available")?.missing() {
            u.send(this, "setPoints", &[u.get(value, "points_available")?])?;
            branch_points = Number(f64::from(
                u.int(u.send(this, "getBranchPoints", &[])?) as u32
            ));
            u.send(this, "setSkillProgress", &[branch_points])?;
        }
        if !u.get(value, "trees")?.missing() {
            u.set(this, "points_aviable", u.get(value, "points_available")?)?;
            u.send(this, "updatePerkTrees", &[u.get(value, "trees")?])?;
        }

        if !u.get(value, "perks")?.missing() {
            u.send(this, "updatePerks", &[u.get(value, "perks")?])?;
        }
        if !u.equals(u.get(value, "experience_next_level")?, Number(0.0))
            && !u.get(value, "experience_delta")?.missing()
            && u.compare(
                u.get(value, "experience_delta")?,
                u.get(value, "experience_current")?,
                Comparison::Greater,
            )
        {
            u.set(
                value,
                "experience_delta",
                u.get(value, "experience_current")?,
            )?;
        }
        u.send(this, "checkButton", &[])?;
        Ok(Undefined)
    }

    fn create_perk_tree(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "_treesData")?, "push", &[value])?;
        u.send(this, "createPerkTrees", &[u.get(this, "_treesData")?])?;
        Ok(Undefined)
    }

    fn set_char_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(this, "setCharacteristics", &[value])?;
        Ok(Undefined)
    }

    fn update_props(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut branch: Value;
        let br = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(k, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            branch = u.at(u.get(this, "_branches")?, k)?;
            u.send(
                br,
                "push",
                &[u.record(&[
                    ("id", u.get(u.send(branch, "getData", &[])?, "id")?),
                    ("value", u.get(branch, "selectedIndex")?),
                ])],
            )?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0)) as u32));
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("on_skills_tree_selection_changed"), br],
        )?;
        Ok(Undefined)
    }

    fn on_render_props(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRenderProps")?,
            ],
        )?;
        u.send(this, "updateProps", &[])?;
        Ok(Undefined)
    }

    fn on_perk_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        _ = u.get(e, "target")?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRenderProps")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn create_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut s: Value;
        let mut prop_value: Value;
        _ = Number(f64::from(u.int(u.get(value, "opened")?)));
        let item_data = u.get(u.at(u.get(value, "slots")?, Number(0.0))?, "properties")?;
        if !(u.truth(item_data)) {
            return Ok(Undefined);
        }
        {
            let iteration_values = item_data;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                s = key_of;
                prop_value = u.at(item_data, s)?;
                u.set(prop_value, "value", Number(0.0))?;
                u.set(prop_value, "new_value", Number(0.0))?;
                u.send(u.get(this, "_perkItems")?, "push", &[prop_value])?;
            }
        }
        Ok(Undefined)
    }

    fn create_perk_trees(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut br: Value;
        let mut ch: Value;
        _ = Number(f64::from(u.int(Number(300.0))));
        let v_br_margin = Number(f64::from(u.int(Number(150.0))));
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.compare(
                u.path(this, &["_branches", "length"])?,
                i,
                Comparison::LessEqual,
            )) || (!(u.truth(u.at(u.get(this, "_branches")?, i)?)))
            {
                br = u.construct(u.class("MovieClip")?, &[])?;
                u.send(
                    br,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "CHANGE")?,
                        u.get(this, "onPerkUpdate")?,
                    ],
                )?;
                u.set(br, "rotation", Number(90.0))?;
                u.send(u.get(this, "_branches")?, "push", &[br])?;
                u.set(br, "name", u.plus(u.text("perk_tress_"), u.string(i)))?;
                u.set(br, "index", i)?;
                u.put(
                    u.get(this, "_branchesDict")?,
                    u.get(u.at(value, i)?, "id")?,
                    br,
                )?;
                ch = u.cast(
                    u.send(br, "getChildByName", &[u.text("icon")])?,
                    u.class("MovieClip")?,
                );
                if u.truth(ch) {
                    u.send(ch, "gotoAndStop", &[u.plus(i, Number(1.0))])?;
                }
                u.send(br, "setData", &[u.at(value, i)?])?;
                u.send(this, "createStats", &[u.at(value, i)?])?;
                u.send(this, "addChild", &[br])?;
                u.send(br, "unlock", &[Number(0.0)])?;
            } else {
                br = u.at(u.get(this, "_branches")?, i)?;
            }
            u.set(br, "scaleX", Number(1.6))?;
            u.set(br, "scaleY", Number(1.6))?;
            u.set(
                br,
                "x",
                u.plus(
                    Number(610.0),
                    Number((u.number(v_br_margin)) * (u.number(i))),
                ),
            )?;
            u.set(br, "y", Number(130.0))?;
            u.send(this, "addChild", &[br])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            this,
            "_charStats",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_perkItems")?],
            )?,
        )?;
        Ok(Undefined)
    }

    fn check_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer_data: Value;

        let mut br: Value;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        let skills_data = u.at(
            u.get(this, "_skillsProgressArray")?,
            u.get(this, "_activeSkillBranch")?,
        )?;
        if u.truth(skills_data) {
            u.send(u.class("survarium.Util")?, "logObject", &[skills_data])?;
            u.set(
                u.get(this, "btn_reroll")?,
                "enabled",
                Flag(u.compare(
                    u.get(skills_data, "points")?,
                    Number(0.0),
                    Comparison::Greater,
                )),
            )?;
        }
        let l = Number(f64::from(
            u.int(u.path(this, &["_skillsArray", "length"])?) as u32
        ));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer_data = u.at(u.get(this, "_skillsArray")?, i)?;
            if (!u.equals(
                u.get(renderer_data, "value")?,
                u.get(renderer_data, "newValue")?,
            )) || (!u.equals(
                Number(f64::from(u.int(u.get(renderer_data, "setValue")?))),
                Number(f64::from(u.int(u.get(renderer_data, "newSetValue")?))),
            )) {
                u.set(u.get(this, "btn_set")?, "enabled", Flag(true))?;
                u.set(u.get(this, "btn_cancel")?, "enabled", Flag(true))?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if !(u.truth(u.get(this, "_branches")?)) {
            return Ok(Undefined);
        }
        let mut j = Number(0.0);
        while u.compare(j, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, j)?;
            if u.truth(u.send(br, "anyChanges", &[])?) {
                u.set(u.get(this, "btn_set")?, "enabled", Flag(true))?;
                u.set(u.get(this, "btn_cancel")?, "enabled", Flag(true))?;
                break;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        j = Number(0.0);
        while u.compare(j, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, j)?;
            if u.compare(
                u.get(u.send(br, "getData", &[])?, "openedOrigin")?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.set(u.get(this, "btn_reroll")?, "enabled", Flag(true))?;
                break;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn close_window(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        if u.truth(u.get(this, "_others")?) {
            u.set(this, "visible", Flag(false))?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
            )?;
            return Ok(Undefined);
        }
        u.base_send(this, "survarium.controls.UIWindow", "closeWindow", &[e])?;
        if u.truth(u.path(this, &["btn_cancel", "enabled"])?) {
            u.send(this, "cancelChanges", &[Null])?;
        }
        Ok(Undefined)
    }

    fn show_avatars(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let v_avatars: Value;
        let mut i: Value;
        let mut icon: Value;
        let mut v_object: Value;
        if !(u.truth(u.path(this, &["avatarList", "visible"])?)) {
            v_avatars = u.construct(u.class("Array")?, &[])?;
            i = Number(0.0);
            while u.compare(i, Number(10.0), Comparison::Less) {
                u.iteration()?;
                icon = u.construct(u.class("MovieClip")?, &[])?;
                u.send(
                    icon,
                    "gotoAndStop",
                    &[u.plus(Number((u.number(i)) % (2.0)), Number(1.0))],
                )?;
                v_object = u.record(&[("name", u.text("Нагибатель")), ("icon", icon)]);
                u.send(v_avatars, "push", &[v_object])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            u.send(event, "stopImmediatePropagation", &[])?;
            u.send(
                u.get(this, "avatarList")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onStageClick")?,
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onStageClick")?,
                ],
            )?;
            u.send(this, "addChild", &[u.get(this, "avatarList")?])?;
            u.set(u.get(this, "avatarList")?, "visible", Flag(true))?;
            u.set(
                u.path(this, &["avatarList", "list"])?,
                "dataProvider",
                u.construct(u.class("scaleform.clik.data.DataProvider")?, &[v_avatars])?,
            )?;
        } else {
            u.send(this, "hideAvatars", &[])?;
        }
        Ok(Undefined)
    }

    fn on_stage_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if !(u.truth(u.get(this, "stage")?)) {
            return Ok(Undefined);
        }
        if u.path(this, &["stage", "focus"])? == u.get(this, "avatarList")? {
            return Ok(Undefined);
        }
        if u.equals(u.get(e, "currentTarget")?, u.get(this, "avatarList")?) {
            u.send(e, "stopImmediatePropagation", &[])?;
        } else {
            u.send(this, "hideAvatars", &[])?;
        }
        Ok(Undefined)
    }

    fn hide_avatars(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "avatarList")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onStageClick")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onStageClick")?,
            ],
        )?;
        u.set(u.get(this, "avatarList")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn hide_tituls(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "titulList")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onStageClickTitul")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onStageClickTitul")?,
            ],
        )?;
        u.set(u.get(this, "titulList")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn set_new_titul(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_list = u.path(this, &["titulList", "list"])?;
        _ = u.send(
            v_list,
            "getRendererAt",
            &[
                u.get(v_list, "selectedIndex")?,
                u.get(v_list, "scrollPosition")?,
            ],
        )?;
        u.send(this, "hideTituls", &[])?;
        Ok(Undefined)
    }

    fn set_new_avatar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_list = u.path(this, &["avatarList", "list"])?;
        _ = u.send(
            v_list,
            "getRendererAt",
            &[
                u.get(v_list, "selectedIndex")?,
                u.get(v_list, "scrollPosition")?,
            ],
        )?;
        u.send(this, "hideAvatars", &[])?;
        Ok(Undefined)
    }

    fn on_stage_click_titul(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if !(u.truth(u.get(this, "stage")?)) {
            return Ok(Undefined);
        }
        if u.path(this, &["stage", "focus"])? == u.get(this, "titulList")? {
            return Ok(Undefined);
        }
        if u.equals(u.get(e, "currentTarget")?, u.get(this, "titulList")?) {
            u.send(e, "stopImmediatePropagation", &[])?;
        } else {
            u.send(this, "hideTituls", &[])?;
        }
        Ok(Undefined)
    }

    fn scroll_achiv(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn save_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut skill: Value;
        let mut own: Value;

        let mut id: Value;
        u.set(u.get(this, "newSkills")?, "length", Number(0.0))?;
        _ = Number(f64::from(
            u.int(u.path(this, &["_skillsArray", "length"])?) as u32
        ));
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_skillsArray", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            skill = u.at(u.get(this, "_skillsArray")?, i)?;
            own = Number(f64::from(u.int(Number(
                (f64::from(u.int(u.get(skill, "newValue")?)))
                    - (f64::from(u.int(u.get(skill, "newSetValue")?))),
            ))));
            if u.compare(own, Number(0.0), Comparison::Greater) {
                u.send(
                    u.get(this, "newSkills")?,
                    "push",
                    &[u.record(&[
                        ("id", Number(f64::from(u.int(u.get(skill, "id")?) as u32))),
                        ("value", Number(f64::from(u.int(own) as u32))),
                    ])],
                )?;
            }
            if u.compare(
                Number(f64::from(u.int(u.get(skill, "newSetValue")?))),
                Number(0.0),
                Comparison::Greater,
            ) {
                u.send(
                    u.get(this, "newSkills")?,
                    "push",
                    &[u.record(&[
                        (
                            "id",
                            Number(f64::from(u.int(u.plus(
                                u.get(u.class("survarium.char.CharWindow")?, "SET_RANK_IDS")?,
                                Number(f64::from(u.int(u.get(skill, "id")?))),
                            )) as u32)),
                        ),
                        (
                            "value",
                            Number(f64::from(u.int(u.get(skill, "newSetValue")?) as u32)),
                        ),
                    ])],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let kept = u.send(
            u.class("survarium.char.SkillBuilds")?,
            "setRanks",
            &[u.send(u.class("survarium.char.SkillBuilds")?, "shown", &[])?],
        )?;
        {
            let iteration_values = kept;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                if (u
                    .send(
                        u.class("survarium.char.SkillBuilds")?,
                        "pool",
                        &[Number(f64::from(
                            u.int(Number((f64::from(u.int(id))) / (100.0))),
                        ))],
                    )?
                    .missing())
                    && (u.compare(
                        Number(f64::from(u.int(u.at(kept, id)?))),
                        Number(0.0),
                        Comparison::Greater,
                    ))
                {
                    u.send(
                        u.get(this, "newSkills")?,
                        "push",
                        &[u.record(&[
                            (
                                "id",
                                Number(f64::from(u.int(u.plus(
                                    u.get(u.class("survarium.char.CharWindow")?, "SET_RANK_IDS")?,
                                    Number(f64::from(u.int(id))),
                                )) as u32)),
                            ),
                            ("value", Number(f64::from(u.int(u.at(kept, id)?) as u32))),
                        ])],
                    )?;
                }
            }
        }
        i = Number(0.0);
        while u.compare(i, u.path(this, &["newSkills", "length"])?, Comparison::Less) {
            u.iteration()?;

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("apply_skills"), u.get(this, "newSkills")?],
        )?;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn reroll_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("reroll_ok_clicked"),
                Number(f64::from(u.int(u.get(this, "_activeSkillBranch")?) as u32)),
                Number(0.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn cancel_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut skill: Value;
        _ = Number(f64::from(
            u.int(u.path(this, &["_skillsArray", "length"])?) as u32
        ));
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_skillsArray", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            skill = u.at(u.get(this, "_skillsArray")?, i)?;
            u.set(skill, "newValue", u.get(skill, "value")?)?;
            u.set(
                skill,
                "newSetValue",
                Number(f64::from(u.int(u.get(skill, "setValue")?))),
            )?;
            u.set(
                skill,
                "newOwn",
                Number(
                    (f64::from(u.int(u.get(skill, "value")?)))
                        - (f64::from(u.int(u.get(skill, "setValue")?))),
                ),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.truth(u.get(this, "_data")?) {
            u.send(
                this,
                "setPoints",
                &[u.path(this, &["_data", "points_available"])?],
            )?;
        }
        u.send(
            this,
            "fillSkillsList",
            &[u.get(this, "_activeSkillBranch")?],
        )?;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn set_points(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(
            u.get(this, "point_available_value")?,
            "text",
            u.send(value, "toString", &[])?,
        )?;
        u.set(this, "points_aviable", value)?;
        Ok(Undefined)
    }

    fn update_perks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut br: Value;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        let mut j = Number(0.0);
        while u.compare(j, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, j)?;
            u.send(br, "selectPerks", &[value])?;
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn update_perk_trees(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut br: Value;

        let mut j = Number(0.0);
        while u.compare(j, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, j)?;
            u.send(br, "unlock", &[Number(0.0)])?;
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        if u.equals(u.get(value, "length")?, Number(0.0)) {
            u.send(this, "resetProps", &[])?;
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branchesDict")?, u.get(u.at(value, i)?, "id")?)?;
            u.send(br, "unlock", &[u.get(u.at(value, i)?, "points")?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn check_points(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut br: Value;
        let mut total_selected = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_branches", "length"])?, Comparison::Less) {
            u.iteration()?;
            br = u.at(u.get(this, "_branches")?, i)?;
            total_selected = Number(f64::from(
                u.int(u.plus(total_selected, u.send(br, "getDiff", &[])?)),
            ));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            this,
            "setPoints",
            &[Number(
                (u.number(u.path(this, &["_data", "points_available"])?))
                    - (u.number(total_selected)),
            )],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TABS_ROW_Y", Number(140.0))?;
        u.set(this, "PANE_X", Number(-7.0))?;
        u.set(this, "PANE_Y", Number(-4.0))?;
        u.set(this, "ROW_GAP", Number(6.0))?;
        u.set(this, "BUILD_ICON", Number(42.0))?;
        u.set(this, "PICK_CELL", Number(42.0))?;
        u.set(this, "PICK_PAD", Number(10.0))?;
        u.set(this, "RENDERER_TOP", Number(12.0))?;
        u.set(this, "RENDERER_H", Number(128.0))?;
        u.set(this, "SET_RANK_IDS", Number(1000.0))?;
        u.set(this, "SET_SPACE", Number(18.0))?;
        u.set(this, "BAR_ORNAMENT", Number(40.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SKILL_LEVELS", Number(25.0))?;
        u.set(this, "POINTS_PER_LEVEL", Number(5.0))?;
        u.set(this, "_treesData", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_branches", u.construct(u.class("Vector")?, &[])?)?;
        u.set(
            this,
            "_branchesDict",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_perkItems", u.list(&[]))?;
        u.set(this, "_startStats", u.list(&[]))?;
        u.set(
            this,
            "_skillContainer",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(
            this,
            "_skillRenderers",
            u.construct(u.class("Array")?, &[])?,
        )?;
        u.set(
            this,
            "_skillsPropDict",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_skillsArray", u.list(&[]))?;
        u.set(this, "_skillsProgressArray", u.list(&[]))?;
        u.set(this, "_activeSkillBranch", Number(-1.0))?;
        u.set(this, "newSkills", u.list(&[]))?;
        u.set(this, "_buildButtons", u.list(&[]))?;
        u.set(this, "_buildFaces", u.list(&[]))?;
        u.set(this, "_treeY", Number(180.0))?;
        u.set(this, "_stepV", Number(135.0))?;
        u.base_init(this, "survarium.controls.UIWindow", &[])?;
        u.send(
            this,
            "addEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "init")?],
        )?;
        Ok(Undefined)
    }
}

pub mod perk_tip_renderer {
    use super::*;
    pub const PERK_TIP_RENDERER: Panel = Panel {
        name: "survarium.char.PerkTipRenderer",
        base: "scaleform.clik.controls.TipRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("textFieldProp", Kind::Reference),
            Field("line", Kind::Reference),
            Field("background", Kind::Reference),
            Field("MIN_SIZE", Kind::Uint),
            Write("data", set_data),
            Method("invalidateData", invalidate_data),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn invalidate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["_data", "description_2_string"])?) {
            u.set(u.get(this, "line")?, "visible", Flag(true))?;
            u.set(u.get(this, "textFieldProp")?, "width", Number(250.0))?;
            u.set(u.get(this, "textFieldProp")?, "multiline", Flag(true))?;
            u.set(u.get(this, "textFieldProp")?, "wordWrap", Flag(true))?;
            u.set(
                u.get(this, "textFieldProp")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
            u.set(
                u.get(this, "textFieldProp")?,
                "text",
                u.path(this, &["_data", "description_2_string"])?,
            )?;
        } else {
            u.set(u.get(this, "line")?, "visible", Flag(false))?;
            u.set(u.get(this, "textFieldProp")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "textFieldProp")?,
                "y",
                u.path(this, &["textField", "y"])?,
            )?;
            u.set(u.get(this, "textFieldProp")?, "height", Number(1.0))?;
            u.set(u.get(this, "textFieldProp")?, "text", u.text(""))?;
        }
        let padding = Number(f64::from(u.int(Number(8.0)) as u32));
        let tip_width = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "MIN_SIZE")?,
                u.add(&[
                    u.path(this, &["textFieldProp", "textWidth"])?,
                    padding,
                    Number(2.0),
                ]),
            ],
        )?) as u32));
        u.set(u.get(this, "textField")?, "wordWrap", Flag(true))?;
        u.set(u.get(this, "textField")?, "multiline", Flag(true))?;
        u.set(u.get(this, "textField")?, "width", tip_width)?;
        u.set(
            u.get(this, "textField")?,
            "text",
            u.path(this, &["_data", "description_1"])?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "height",
            u.plus(u.path(this, &["textField", "textHeight"])?, Number(5.0)),
        )?;
        u.set(
            u.get(this, "background")?,
            "width",
            u.plus(tip_width, padding),
        )?;
        if u.truth(u.path(this, &["line", "visible"])?) {
            u.set(
                u.get(this, "textFieldProp")?,
                "y",
                u.add(&[
                    u.path(this, &["textField", "y"])?,
                    u.path(this, &["textField", "textHeight"])?,
                    Number(13.0),
                ]),
            )?;
            u.set(
                u.get(this, "line")?,
                "y",
                Number((u.number(u.path(this, &["textFieldProp", "y"])?)) - (4.0)),
            )?;
            u.set(
                u.get(this, "line")?,
                "width",
                Number((u.number(tip_width)) - (10.0)),
            )?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.add(&[
                    u.path(this, &["textFieldProp", "y"])?,
                    u.path(this, &["textFieldProp", "textHeight"])?,
                    Number(11.0),
                ]),
            )?;
        } else {
            u.set(
                u.get(this, "background")?,
                "height",
                u.add(&[
                    u.path(this, &["textField", "y"])?,
                    u.path(this, &["textField", "textHeight"])?,
                    Number(11.0),
                ]),
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MIN_SIZE", Number(100.0))?;
        u.base_init(this, "scaleform.clik.controls.TipRenderer", &[])?;
        let style_sheet = u.get(u.class("MainScene")?, "textStyleSheet")?;
        u.set(u.get(this, "textField")?, "styleSheet", style_sheet)?;
        u.set(u.get(this, "textFieldProp")?, "styleSheet", style_sheet)?;
        Ok(Undefined)
    }
}

pub mod player_skills {
    use super::*;
    pub const PLAYER_SKILLS: Panel = Panel {
        name: "survarium.char.PlayerSkills",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PLACE", Kind::Number),
            Field("_pending", Kind::Reference),
            Method("take", take),
            Method("claim", claim),
            Method("parse", parse),
            Method("whole", whole),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        if (((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing()))
            || (!u.equals(
                Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?)),
                u.get(this, "PLACE")?,
            ))
        {
            return Ok(Flag(false));
        }
        u.set(this, "_pending", u.send(this, "parse", &[rows])?)?;
        Ok(Flag(true))
    }

    fn claim(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ranks = u.get(this, "_pending")?;
        u.set(this, "_pending", Null)?;
        Ok(ranks)
    }

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut entry: Value;
        let mut pair: Value;
        let mut id: Value;
        let mut points: Value;
        let head = u.send(
            u.string(u.get(u.at(rows, Number(0.0))?, "nickname")?),
            "split",
            &[u.text(";")],
        )?;
        if ((!u.equals(u.get(head, "length")?, Number(2.0)))
            || (!u.equals(u.at(head, Number(0.0))?, u.text("G1"))))
            || (!(u.truth(u.send(this, "whole", &[u.at(head, Number(1.0))?])?)))
        {
            return Ok(Null);
        }
        let ranks = u.list(&[]);
        let seen = u.record(&[]);
        let mut i = Number(f64::from(u.int(Number(1.0))));
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.at(rows, i)?.missing())
                || (!u.equals(
                    Number(u.number(u.get(u.at(rows, i)?, "place")?)),
                    u.plus(u.get(this, "PLACE")?, i),
                ))
            {
                return Ok(Null);
            }
            {
                let iteration_values = u.send(
                    u.string(u.get(u.at(rows, i)?, "nickname")?),
                    "split",
                    &[u.text(",")],
                )?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    entry = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                    pair = u.send(entry, "split", &[u.text(".")])?;
                    if ((!u.equals(u.get(pair, "length")?, Number(2.0)))
                        || (!(u.truth(u.send(this, "whole", &[u.at(pair, Number(0.0))?])?))))
                        || (!(u.truth(u.send(this, "whole", &[u.at(pair, Number(1.0))?])?)))
                    {
                        return Ok(Null);
                    }
                    id = Number(f64::from(
                        u.int(Number(f64::from(u.int(u.at(pair, Number(0.0))?) as u32))) as u32,
                    ));
                    points = Number(f64::from(
                        u.int(Number(f64::from(u.int(u.at(pair, Number(1.0))?) as u32))) as u32,
                    ));
                    if (((u.equals(points, Number(0.0)))
                        || (u.compare(points, Number(255.0), Comparison::Greater)))
                        || (u.compare(id, Number(65535.0), Comparison::Greater)))
                        || (u.truth(u.at(seen, id)?))
                    {
                        return Ok(Null);
                    }
                    u.put(seen, id, Flag(true))?;
                    u.send(ranks, "push", &[u.record(&[("id", id), ("value", points)])])?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(
            if u.equals(
                u.get(ranks, "length")?,
                Number(f64::from(u.int(u.at(head, Number(1.0))?) as u32)),
            ) {
                ranks
            } else {
                Null
            },
        )
    }

    fn whole(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth(u.send(
            u.pattern("^[0-9]{1,6}$", "")?,
            "test",
            &[text],
        )?)))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PLACE", Number(2097600000.0))?;
        Ok(Undefined)
    }
}

pub mod skill_builds {
    use super::*;
    pub const SKILL_BUILDS: Panel = Panel {
        name: "survarium.char.SkillBuilds",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("COUNT", Kind::Int),
            Field("SET_GREEN", Kind::Uint),
            Field("SET", Kind::Int),
            Field("REFUSED", Kind::Int),
            Field("ICON_SET", Kind::Int),
            Field("ICON_REFUSED", Kind::Int),
            Field("PENDING_MS", Kind::Int),
            Field("_ranks", Kind::Reference),
            Field("_active", Kind::Int),
            Field("_asked", Kind::Reference),
            Field("_icons", Kind::Reference),
            Field("_setRanks", Kind::Reference),
            Field("_pools", Kind::Reference),
            Field("_iconAsked", Kind::Reference),
            Field("_skills", Kind::Reference),
            Field("changed", Kind::Reference),
            Field("ask", Kind::Reference),
            Field("askIcon", Kind::Reference),
            Read("known", get_known),
            Method("shown", shown),
            Method("ranks", ranks),
            Method("setRanks", set_ranks),
            Method("pool", pool),
            Method("icon", icon),
            Method("pickIcon", pick_icon),
            Method("recordSkill", record_skill),
            Method("iconSkill", icon_skill),
            Method("buildIcon", build_icon),
            Method("skillIcon", skill_icon),
            Method("spent", spent),
            Method("choose", choose),
            Method("parseRows", parse_rows),
            Method("take", take),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn get_known(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_ranks")?.missing()))
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if !u.get(this, "_asked")?.missing() {
                Number(f64::from(u.int(u.path(this, &["_asked", "build"])?)))
            } else {
                u.get(this, "_active")?
            },
        ))))
    }

    fn ranks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(
            if (!u.get(this, "_ranks")?.missing())
                && (!u.at(u.get(this, "_ranks")?, build)?.missing())
            {
                u.at(u.get(this, "_ranks")?, build)?
            } else {
                u.record(&[])
            },
        )
    }

    fn set_ranks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(
            if ((u.compare(build, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(build, u.get(this, "COUNT")?, Comparison::Less)))
                && (!u.at(u.get(this, "_setRanks")?, build)?.missing())
            {
                u.at(u.get(this, "_setRanks")?, build)?
            } else {
                u.record(&[])
            },
        )
    }

    fn pool(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tree = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(
            if !u.at(u.get(this, "_pools")?, u.string(tree))?.missing() {
                u.at(u.get(this, "_pools")?, u.string(tree))?
            } else {
                Null
            },
        )
    }

    fn icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        if (!u.get(this, "_iconAsked")?.missing())
            && (u.equals(
                Number(f64::from(u.int(u.path(this, &["_iconAsked", "build"])?))),
                build,
            ))
        {
            return Ok(Number(f64::from(u.int(Number(f64::from(
                u.int(u.path(this, &["_iconAsked", "skill"])?),
            ))))));
        }
        Ok(Number(f64::from(u.int(
            if (u.compare(build, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(build, u.get(this, "COUNT")?, Comparison::Less))
            {
                Number(f64::from(u.int(u.at(u.get(this, "_icons")?, build)?)))
            } else {
                Number(0.0)
            },
        ))))
    }

    fn pick_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        let skill = Number(f64::from(u.int(Value::arg(args, 1))));
        if (((u.get(this, "_ranks")?.missing())
            || (u.compare(build, Number(0.0), Comparison::Less)))
            || (u.compare(build, u.get(this, "COUNT")?, Comparison::GreaterEqual)))
            || (u.equals(skill, u.send(this, "icon", &[build])?))
        {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_iconAsked",
            u.record(&[
                ("build", build),
                ("skill", skill),
                ("at", u.builtin(Builtin::Time, &[])?),
            ]),
        )?;
        if !u.get(this, "askIcon")?.missing() {
            u.send(this, "askIcon", &[build, skill])?;
        }
        Ok(Undefined)
    }

    fn record_skill(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prop = Value::arg(args, 0);
        u.put(
            u.get(this, "_skills")?,
            Number(f64::from(u.int(u.get(prop, "id")?))),
            prop,
        )?;
        Ok(Undefined)
    }

    fn icon_skill(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut id: Value;
        let mut points: Value;
        let mut prop: Value;
        let mut row: Value;
        let picked = Number(f64::from(u.int(u.send(this, "icon", &[build])?)));
        if u.compare(picked, Number(0.0), Comparison::Greater) {
            return Ok(Number(f64::from(u.int(picked))));
        }
        let mut best = Number(0.0);
        let mut best_points = Number(0.0);
        let mut best_row = Number(0.0);
        let held = u.send(this, "ranks", &[build])?;
        {
            let iteration_values = held;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                points = Number(f64::from(u.int(Number(f64::from(u.int(u.at(held, id)?))))));
                prop = u.at(u.get(this, "_skills")?, Number(f64::from(u.int(id))))?;
                row = Number(f64::from(u.int(if !prop.missing() {
                    Number(f64::from(u.int(u.get(prop, "row")?)))
                } else {
                    Number(0.0)
                })));
                if (u.compare(points, best_points, Comparison::Greater))
                    || ((u.equals(points, best_points))
                        && ((u.compare(row, best_row, Comparison::Greater))
                            || ((u.equals(row, best_row))
                                && (u.compare(
                                    Number(f64::from(u.int(id))),
                                    best,
                                    Comparison::Less,
                                )))))
                {
                    best = Number(f64::from(u.int(Number(f64::from(u.int(id))))));
                    best_points = Number(f64::from(u.int(points)));
                    best_row = Number(f64::from(u.int(row)));
                }
            }
        }
        Ok(Number(f64::from(u.int(best))))
    }

    fn build_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        let size = Number(u.number(Value::arg(args, 1)));

        let skill = Number(f64::from(u.int(u.send(this, "iconSkill", &[build])?)));
        Ok(if u.compare(skill, Number(0.0), Comparison::Greater) {
            u.send(this, "skillIcon", &[skill, size])?
        } else {
            Null
        })
    }

    fn skill_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill = Number(f64::from(u.int(Value::arg(args, 0))));
        let size = Number(u.number(Value::arg(args, 1)));

        let icon069 = u.construct(u.class("survarium.char.SkillIcon069")?, &[])?;
        if u.truth(u.send(icon069, "show", &[skill])?) {
            u.set(
                icon069,
                "scaleX",
                u.set(icon069, "scaleY", Number((u.number(size)) / (34.0)))?,
            )?;
            return Ok(icon069);
        }
        let prop = u.at(u.get(this, "_skills")?, skill)?;
        if prop.missing() {
            return Ok(Null);
        }
        let perk = u.cast(
            u.builtin(Builtin::Definition, &[u.text("PerkIconContainer")])?,
            u.class("Class")?,
        );
        let perk_ = u.cast(u.construct(perk, &[])?, u.class("MovieClip")?);
        u.send(
            perk_,
            "gotoAndStop",
            &[u.plus(
                Number(f64::from(u.int(u.get(prop, "branch")?))),
                Number(1.0),
            )],
        )?;
        u.send(
            u.get(perk_, "icons")?,
            "gotoAndStop",
            &[u.plus(Number(f64::from(u.int(u.get(prop, "icon")?))), Number(1.0))],
        )?;
        let box_ = u.send(perk_, "getBounds", &[perk_])?;
        let scale = Number(
            (u.number(size))
                / (u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[u.get(box_, "width")?, u.get(box_, "height")?],
                )?)),
        );
        u.set(perk_, "scaleX", u.set(perk_, "scaleY", scale)?)?;
        u.set(
            perk_,
            "x",
            Number(
                (-(u.number(u.plus(
                    u.get(box_, "x")?,
                    Number((u.number(u.get(box_, "width")?)) / (2.0)),
                )))) * (u.number(scale)),
            ),
        )?;
        u.set(
            perk_,
            "y",
            Number(
                (-(u.number(u.plus(
                    u.get(box_, "y")?,
                    Number((u.number(u.get(box_, "height")?)) / (2.0)),
                )))) * (u.number(scale)),
            ),
        )?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.send(holder, "addChild", &[perk_])?;
        Ok(holder)
    }

    fn spent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut id: Value;
        let mut sum = Number(0.0);
        let held = u.send(this, "ranks", &[build])?;
        {
            let iteration_values = held;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                id = u.coerce(key_of, Kind::String);
                sum = Number(f64::from(
                    u.int(u.plus(sum, Number(f64::from(u.int(u.at(held, id)?))))),
                ));
            }
        }
        Ok(Number(f64::from(u.int(sum))))
    }

    fn choose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let build = Number(f64::from(u.int(Value::arg(args, 0))));
        if (((u.get(this, "_ranks")?.missing())
            || (u.compare(build, Number(0.0), Comparison::Less)))
            || (u.compare(build, u.get(this, "COUNT")?, Comparison::GreaterEqual)))
            || (u.equals(build, u.send(this, "shown", &[])?))
        {
            return Ok(Flag(false));
        }
        u.set(
            this,
            "_asked",
            u.record(&[("build", build), ("at", u.builtin(Builtin::Time, &[])?)]),
        )?;
        if !u.get(this, "ask")?.missing() {
            u.send(this, "ask", &[build])?;
        }
        Ok(Flag(true))
    }

    fn parse_rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut row: Value;
        let mut f: Value;
        let mut given: Value;
        let mut p: Value;
        let mut at: Value;
        let mut set: Value;
        let mut held: Value;
        let mut entry: Value;
        let mut pair: Value;
        let builds = u.list(&[]);
        let sets = u.list(&[]);
        let icons = u.list(&[
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
        ]);
        let pools = u.record(&[]);
        let mut b = Number(0.0);
        while u.compare(b, u.get(this, "COUNT")?, Comparison::Less) {
            u.iteration()?;
            u.send(builds, "push", &[u.record(&[])])?;
            u.send(sets, "push", &[u.record(&[])])?;
            b = Number(f64::from(u.int(Number((u.number(b)) + 1.0))));
        }
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                f = u.send(row, "split", &[u.text(";")])?;
                if u.equals(u.at(f, Number(0.0))?, u.text("P")) {
                    {
                        let iteration_values =
                            if (u.compare(u.get(f, "length")?, Number(1.0), Comparison::Greater))
                                && (!u.equals(u.at(f, Number(1.0))?, u.text("")))
                            {
                                u.send(u.string(u.at(f, Number(1.0))?), "split", &[u.text(",")])?
                            } else {
                                u.list(&[])
                            };
                        for key_of in u.keys(iteration_values)? {
                            u.iteration()?;
                            given = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                            p = u.send(given, "split", &[u.text(":")])?;
                            u.put(
                                pools,
                                u.string(Number(f64::from(u.int(u.at(p, Number(0.0))?)))),
                                u.record(&[
                                    ("points", Number(f64::from(u.int(u.at(p, Number(1.0))?)))),
                                    ("kits", Number(f64::from(u.int(u.at(p, Number(2.0))?)))),
                                    ("set", u.string(u.at(p, Number(3.0))?)),
                                ]),
                            )?;
                        }
                    }
                    continue;
                }
                at = Number(f64::from(
                    u.int(Number((f64::from(u.int(u.at(f, Number(1.0))?))) - (1.0))),
                ));
                set = Flag(u.equals(u.at(f, Number(0.0))?, u.text("T")));
                if ((((!u.equals(u.at(f, Number(0.0))?, u.text("S"))) && (!(u.truth(set))))
                    || (u.compare(at, Number(0.0), Comparison::Less)))
                    || (u.compare(at, u.get(this, "COUNT")?, Comparison::GreaterEqual)))
                    || (u.compare(
                        u.get(f, "length")?,
                        if u.truth(set) {
                            Number(3.0)
                        } else {
                            Number(4.0)
                        },
                        Comparison::Less,
                    ))
                {
                    continue;
                }
                if !(u.truth(set)) {
                    u.put(icons, at, Number(f64::from(u.int(u.at(f, Number(2.0))?))))?;
                }
                held = u.coerce(
                    if u.truth(set) {
                        u.at(f, Number(2.0))?
                    } else {
                        u.at(f, Number(3.0))?
                    },
                    Kind::String,
                );
                if u.equals(held, u.text("")) {
                    continue;
                }
                {
                    let iteration_values = u.send(held, "split", &[u.text(",")])?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        entry = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                        pair = u.send(entry, "split", &[u.text(".")])?;
                        if u.equals(u.get(pair, "length")?, Number(2.0)) {
                            u.put(
                                u.at(if u.truth(set) { sets } else { builds }, at)?,
                                u.string(Number(f64::from(u.int(u.at(pair, Number(0.0))?)))),
                                Number(f64::from(u.int(u.at(pair, Number(1.0))?))),
                            )?;
                        }
                    }
                }
            }
        }
        Ok(u.record(&[
            ("ranks", builds),
            ("setRanks", sets),
            ("pools", pools),
            ("icons", icons),
        ]))
    }

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let builds = Value::arg(args, 0);
        let active = Number(f64::from(u.int(Value::arg(args, 1))));
        let done = Number(f64::from(u.int(Value::arg(args, 2))));
        let asked = Number(f64::from(u.int(Value::arg(args, 3))));

        let icon_answered: Value;
        let answered: Value;
        let lost: Value;
        let mut redraw = Flag(false);
        u.set(this, "_ranks", u.get(builds, "ranks")?)?;
        u.set(this, "_icons", u.get(builds, "icons")?)?;
        u.set(this, "_setRanks", u.get(builds, "setRanks")?)?;
        u.set(this, "_pools", u.get(builds, "pools")?)?;
        if !u.get(this, "_iconAsked")?.missing() {
            icon_answered = Flag(u.truth({
                let test = {
                    let test = Flag(u.equals(done, u.get(this, "ICON_SET")?));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(done, u.get(this, "ICON_REFUSED")?))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        asked,
                        Number(f64::from(u.int(u.path(this, &["_iconAsked", "build"])?))),
                    ))
                }
            }));
            if (u.truth(icon_answered))
                || (u.compare(
                    Number(
                        (u.number(u.builtin(Builtin::Time, &[])?))
                            - (f64::from(u.int(u.path(this, &["_iconAsked", "at"])?))),
                    ),
                    u.get(this, "PENDING_MS")?,
                    Comparison::Greater,
                ))
            {
                u.set(this, "_iconAsked", Null)?;
            }
        }
        u.set(
            this,
            "_active",
            if (u.compare(active, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(active, u.get(this, "COUNT")?, Comparison::Less))
            {
                active
            } else {
                Number(0.0)
            },
        )?;
        if !u.get(this, "_asked")?.missing() {
            answered = Flag(u.truth({
                let test = {
                    let test = Flag(u.equals(done, u.get(this, "SET")?));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(done, u.get(this, "REFUSED")?))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        asked,
                        Number(f64::from(u.int(u.path(this, &["_asked", "build"])?))),
                    ))
                }
            }));
            lost = Flag(u.compare(
                Number(
                    (u.number(u.builtin(Builtin::Time, &[])?))
                        - (f64::from(u.int(u.path(this, &["_asked", "at"])?))),
                ),
                u.get(this, "PENDING_MS")?,
                Comparison::Greater,
            ));
            if (u.truth(answered)) || (u.truth(lost)) {
                redraw = Flag(u.truth({
                    let test = {
                        let test = Flag(u.equals(done, u.get(this, "REFUSED")?));
                        if u.truth(test) {
                            test
                        } else {
                            {
                                let test = lost;
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(!(u.truth(answered)))
                                }
                            }
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(
                            u.get(this, "_active")?,
                            Number(f64::from(u.int(u.path(this, &["_asked", "build"])?))),
                        ))
                    }
                }));
                u.set(this, "_asked", Null)?;
            }
        }
        if !u.get(this, "changed")?.missing() {
            u.send(this, "changed", &[redraw])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COUNT", Number(5.0))?;
        u.set(this, "SET_GREEN", Number(6061383.0))?;
        u.set(this, "SET", Number(7.0))?;
        u.set(this, "REFUSED", Number(8.0))?;
        u.set(this, "ICON_SET", Number(9.0))?;
        u.set(this, "ICON_REFUSED", Number(10.0))?;
        u.set(this, "PENDING_MS", Number(5000.0))?;
        u.set(
            this,
            "_icons",
            u.list(&[
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Number(0.0),
                Number(0.0),
            ]),
        )?;
        u.set(
            this,
            "_setRanks",
            u.list(&[
                u.record(&[]),
                u.record(&[]),
                u.record(&[]),
                u.record(&[]),
                u.record(&[]),
            ]),
        )?;
        u.set(this, "_pools", u.record(&[]))?;
        u.set(this, "_skills", u.record(&[]))?;
        Ok(Undefined)
    }
}

pub mod skill_icon069 {
    use super::*;
    pub const SKILL_ICON069: Panel = Panel {
        name: "survarium.char.SkillIcon069",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("images", Kind::Reference)],
        instance: &[Field("image", Kind::Reference), Method("show", show)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let skill = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut type_ = Null;

        'choice1: {
            let case_value = skill;
            let choice = if case_value == Number(301.0) {
                0
            } else if case_value == Number(302.0) {
                1
            } else if case_value == Number(303.0) {
                2
            } else if case_value == Number(311.0) {
                3
            } else if case_value == Number(312.0) {
                4
            } else if case_value == Number(314.0) {
                5
            } else if case_value == Number(321.0) {
                6
            } else if case_value == Number(322.0) {
                7
            } else if case_value == Number(323.0) {
                8
            } else if case_value == Number(324.0) {
                9
            } else if case_value == Number(325.0) {
                10
            } else if case_value == Number(334.0) {
                11
            } else if case_value == Number(332.0) {
                12
            } else if case_value == Number(333.0) {
                13
            } else if case_value == Number(341.0) {
                14
            } else if case_value == Number(342.0) {
                15
            } else if case_value == Number(401.0) {
                16
            } else if case_value == Number(402.0) {
                17
            } else if case_value == Number(403.0) {
                18
            } else if case_value == Number(404.0) {
                19
            } else if case_value == Number(411.0) {
                20
            } else if case_value == Number(412.0) {
                21
            } else if case_value == Number(413.0) {
                22
            } else if case_value == Number(414.0) {
                23
            } else if case_value == Number(422.0) {
                24
            } else if case_value == Number(423.0) {
                25
            } else if case_value == Number(431.0) {
                26
            } else if case_value == Number(432.0) {
                27
            } else if case_value == Number(433.0) {
                28
            } else if case_value == Number(441.0) {
                29
            } else if case_value == Number(442.0) {
                30
            } else if case_value == Number(443.0) {
                31
            } else if case_value == Number(444.0) {
                32
            } else if case_value == Number(445.0) {
                33
            } else if case_value == Number(501.0) {
                34
            } else if case_value == Number(502.0) {
                35
            } else if case_value == Number(503.0) {
                36
            } else if case_value == Number(512.0) {
                37
            } else if case_value == Number(513.0) {
                38
            } else if case_value == Number(514.0) {
                39
            } else if case_value == Number(521.0) {
                40
            } else if case_value == Number(522.0) {
                41
            } else if case_value == Number(523.0) {
                42
            } else if case_value == Number(531.0) {
                43
            } else if case_value == Number(532.0) {
                44
            } else if case_value == Number(533.0) {
                45
            } else if case_value == Number(534.0) {
                46
            } else if case_value == Number(535.0) {
                47
            } else if case_value == Number(536.0) {
                48
            } else if case_value == Number(541.0) {
                49
            } else if case_value == Number(542.0) {
                50
            } else if case_value == Number(543.0) {
                51
            } else {
                52
            };
            if choice == 0 {
                type_ = u.class("MedicalSkill069301")?;
                break 'choice1;
            }
            if choice <= 1 {
                type_ = u.class("MedicalSkill069302")?;
                break 'choice1;
            }
            if choice <= 2 {
                type_ = u.class("MedicalSkill069303")?;
                break 'choice1;
            }
            if choice <= 3 {
                type_ = u.class("MedicalSkill069311")?;
                break 'choice1;
            }
            if choice <= 4 {
                type_ = u.class("MedicalSkill069312")?;
                break 'choice1;
            }
            if choice <= 5 {
                type_ = u.class("MedicalSkill069314")?;
                break 'choice1;
            }
            if choice <= 6 {
                type_ = u.class("MedicalSkill069321")?;
                break 'choice1;
            }
            if choice <= 7 {
                type_ = u.class("MedicalSkill069322")?;
                break 'choice1;
            }
            if choice <= 8 {
                type_ = u.class("MedicalSkill069323")?;
                break 'choice1;
            }
            if choice <= 9 {
                type_ = u.class("MedicalSkill069324")?;
                break 'choice1;
            }
            if choice <= 10 {
                type_ = u.class("MedicalSkill069325")?;
                break 'choice1;
            }
            if choice <= 11 {
                type_ = u.class("MedicalSkill069334")?;
                break 'choice1;
            }
            if choice <= 12 {
                type_ = u.class("MedicalSkill069332")?;
                break 'choice1;
            }
            if choice <= 13 {
                type_ = u.class("MedicalSkill069333")?;
                break 'choice1;
            }
            if choice <= 14 {
                type_ = u.class("MedicalSkill069341")?;
                break 'choice1;
            }
            if choice <= 15 {
                type_ = u.class("MedicalSkill069342")?;
                break 'choice1;
            }
            if choice <= 16 {
                type_ = u.class("TechnicalSkill069401")?;
                break 'choice1;
            }
            if choice <= 17 {
                type_ = u.class("TechnicalSkill069402")?;
                break 'choice1;
            }
            if choice <= 18 {
                type_ = u.class("TechnicalSkill069403")?;
                break 'choice1;
            }
            if choice <= 19 {
                type_ = u.class("TechnicalSkill069404")?;
                break 'choice1;
            }
            if choice <= 20 {
                type_ = u.class("TechnicalSkill069411")?;
                break 'choice1;
            }
            if choice <= 21 {
                type_ = u.class("TechnicalSkill069412")?;
                break 'choice1;
            }
            if choice <= 22 {
                type_ = u.class("TechnicalSkill069413")?;
                break 'choice1;
            }
            if choice <= 23 {
                type_ = u.class("TechnicalSkill069414")?;
                break 'choice1;
            }
            if choice <= 24 {
                type_ = u.class("TechnicalSkill069422")?;
                break 'choice1;
            }
            if choice <= 25 {
                type_ = u.class("TechnicalSkill069423")?;
                break 'choice1;
            }
            if choice <= 26 {
                type_ = u.class("TechnicalSkill069431")?;
                break 'choice1;
            }
            if choice <= 27 {
                type_ = u.class("TechnicalSkill069432")?;
                break 'choice1;
            }
            if choice <= 28 {
                type_ = u.class("TechnicalSkill069433")?;
                break 'choice1;
            }
            if choice <= 29 {
                type_ = u.class("TechnicalSkill069441")?;
                break 'choice1;
            }
            if choice <= 30 {
                type_ = u.class("TechnicalSkill069442")?;
                break 'choice1;
            }
            if choice <= 31 {
                type_ = u.class("TechnicalSkill069443")?;
                break 'choice1;
            }
            if choice <= 32 {
                type_ = u.class("TechnicalSkill069444")?;
                break 'choice1;
            }
            if choice <= 33 {
                type_ = u.class("TechnicalSkill069445")?;
                break 'choice1;
            }
            if choice <= 34 {
                type_ = u.class("ArtefactSkill069501")?;
                break 'choice1;
            }
            if choice <= 35 {
                type_ = u.class("ArtefactSkill069502")?;
                break 'choice1;
            }
            if choice <= 36 {
                type_ = u.class("ArtefactSkill069503")?;
                break 'choice1;
            }
            if choice <= 37 {
                type_ = u.class("ArtefactSkill069512")?;
                break 'choice1;
            }
            if choice <= 38 {
                type_ = u.class("ArtefactSkill069513")?;
                break 'choice1;
            }
            if choice <= 39 {
                type_ = u.class("ArtefactSkill069514")?;
                break 'choice1;
            }
            if choice <= 40 {
                type_ = u.class("ArtefactSkill069521")?;
                break 'choice1;
            }
            if choice <= 41 {
                type_ = u.class("ArtefactSkill069522")?;
                break 'choice1;
            }
            if choice <= 42 {
                type_ = u.class("ArtefactSkill069523")?;
                break 'choice1;
            }
            if choice <= 43 {
                type_ = u.class("ArtefactSkill069531")?;
                break 'choice1;
            }
            if choice <= 44 {
                type_ = u.class("ArtefactSkill069532")?;
                break 'choice1;
            }
            if choice <= 45 {
                type_ = u.class("ArtefactSkill069533")?;
                break 'choice1;
            }
            if choice <= 46 {
                type_ = u.class("ArtefactSkill069534")?;
                break 'choice1;
            }
            if choice <= 47 {
                type_ = u.class("ArtefactSkill069535")?;
                break 'choice1;
            }
            if choice <= 48 {
                type_ = u.class("ArtefactSkill069536")?;
                break 'choice1;
            }
            if choice <= 49 {
                type_ = u.class("ArtefactSkill069541")?;
                break 'choice1;
            }
            if choice <= 50 {
                type_ = u.class("ArtefactSkill069542")?;
                break 'choice1;
            }
            if choice <= 51 {
                type_ = u.class("ArtefactSkill069543")?;
                break 'choice1;
            }
            if choice <= 52 {
                u.set(u.get(this, "image")?, "bitmapData", Null)?;
                return Ok(Flag(false));
            }
        }
        if u.at(
            u.get(u.class("survarium.char.SkillIcon069")?, "images")?,
            skill,
        )?
        .missing()
        {
            u.put(
                u.get(u.class("survarium.char.SkillIcon069")?, "images")?,
                skill,
                u.cast(u.construct(type_, &[])?, u.class("BitmapData")?),
            )?;
        }
        u.set(
            u.get(this, "image")?,
            "bitmapData",
            u.at(
                u.get(u.class("survarium.char.SkillIcon069")?, "images")?,
                skill,
            )?,
        )?;
        let inventory = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(skill, Number(535.0)));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(skill, Number(536.0)))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(skill, Number(543.0)))
            }
        }));
        u.set(
            u.get(this, "image")?,
            "height",
            if u.truth(inventory) {
                Number(23.0)
            } else {
                Number(34.0)
            },
        )?;
        u.set(
            u.get(this, "image")?,
            "width",
            if u.truth(inventory) {
                Number(
                    ((u.number(u.path(this, &["image", "height"])?))
                        * (u.number(u.path(this, &["image", "bitmapData", "width"])?)))
                        / (u.number(u.path(this, &["image", "bitmapData", "height"])?)),
                )
            } else {
                Number(34.0)
            },
        )?;
        u.set(
            u.get(this, "image")?,
            "x",
            Number((-(u.number(u.path(this, &["image", "width"])?))) / (2.0)),
        )?;
        u.set(
            u.get(this, "image")?,
            "y",
            Number((-(u.number(u.path(this, &["image", "height"])?))) / (2.0)),
        )?;
        Ok(Flag(true))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "images", u.record(&[]))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(
            this,
            "image",
            u.construct(
                u.class("Bitmap")?,
                &[Null, u.get(u.class("PixelSnapping")?, "AUTO")?, Flag(true)],
            )?,
        )?;
        u.set(
            u.get(this, "image")?,
            "x",
            u.set(u.get(this, "image")?, "y", Number(-17.0))?,
        )?;
        u.send(this, "addChild", &[u.get(this, "image")?])?;
        Ok(Undefined)
    }
}

pub mod skill_names {
    use super::*;
    pub const SKILL_NAMES: Panel = Panel {
        name: "survarium.char.SkillNames",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_names", Kind::Reference),
            Method("record", record),
            Method("get", get),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn record(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        if (!name.missing()) && (!u.equals(name, u.text(""))) {
            u.put(u.get(this, "_names")?, id, name)?;
        }
        Ok(Undefined)
    }

    fn get(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(u.coerce(
            if u.is(u.at(u.get(this, "_names")?, id)?, u.class("String")?) {
                u.at(u.get(this, "_names")?, id)?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_names", u.record(&[]))?;
        Ok(Undefined)
    }
}

pub mod skill_progress_indicator {
    use super::*;
    pub const SKILL_PROGRESS_INDICATOR: Panel = Panel {
        name: "survarium.char.SkillProgressIndicator",
        base: "scaleform.clik.controls.StatusIndicator",
        interfaces: &[],
        shared: &[
            Field("SET_TINT", Kind::Reference),
            Field("PLAIN", Kind::Reference),
        ],
        instance: &[
            Field("radius", Kind::Uint),
            Field("_progressRenderer", Kind::Reference),
            Field("_renderers", Kind::Reference),
            Field("setRanks", Kind::Int),
            Method("registerRenderer", register_renderer),
            Method("draw", draw),
            Method("updatePosition", update_position),
            Method("updateRenderers", update_renderers),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn register_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer_class = Value::arg(args, 0);
        u.set(this, "_progressRenderer", renderer_class)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.StatusIndicator", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateRenderers", &[])?;
            u.send(this, "updatePosition", &[])?;
        }
        Ok(Undefined)
    }

    fn update_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;

        let count = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_renderers")?, i)?;
            u.send(
                renderer,
                "gotoAndStop",
                &[if u.compare(i, u.get(this, "_value")?, Comparison::Less) {
                    Number(1.0)
                } else {
                    Number(2.0)
                }],
            )?;
            u.set(
                u.get(renderer, "transform")?,
                "colorTransform",
                if (u.compare(i, u.get(this, "_value")?, Comparison::Less))
                    && (u.compare(
                        i,
                        Number(
                            (u.number(u.get(this, "_value")?))
                                - (u.number(u.get(this, "setRanks")?)),
                        ),
                        Comparison::GreaterEqual,
                    ))
                {
                    u.get(
                        u.class("survarium.char.SkillProgressIndicator")?,
                        "SET_TINT",
                    )?
                } else {
                    u.get(u.class("survarium.char.SkillProgressIndicator")?, "PLAIN")?
                },
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;

        let mut radians: Value;
        let mut direction: Value;
        let mut pos_x: Value;
        let mut pos_y: Value;
        let count = Number(f64::from(u.int(u.get(this, "_maximum")?)));
        let angle_step = Number(f64::from(u.int(Number(20.0)) as u32));
        if !(u.truth(u.get(this, "_progressRenderer")?)) {
            return Ok(Undefined);
        }
        let mut angle = Number(f64::from(u.int(u.plus(
            Number((-90.0) - (((u.number(count)) / (2.0)) * (u.number(angle_step)))),
            Number((u.number(angle_step)) / (2.0)),
        ))));

        while u.compare(
            u.path(this, &["_renderers", "length"])?,
            count,
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(
                this,
                "removeChild",
                &[u.send(u.get(this, "_renderers")?, "pop", &[])?],
            )?;
        }
        let mut j = Number(0.0);

        while u.compare(j, count, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "_renderers")?, j)?)) {
                renderer = u.construct(u.get(this, "_progressRenderer")?, &[])?;
                u.send(renderer, "gotoAndStop", &[Number(2.0)])?;
                u.put(u.get(this, "_renderers")?, j, renderer)?;
            } else {
                renderer = u.at(u.get(this, "_renderers")?, j)?;
            }
            u.send(this, "addChild", &[renderer])?;
            radians =
                Number((u.number(angle)) * ((u.number(u.get(u.class("Math")?, "PI")?)) / (180.0)));
            direction = u.construct(
                u.class("Point")?,
                &[
                    u.send(u.class("Math")?, "cos", &[radians])?,
                    u.send(u.class("Math")?, "sin", &[radians])?,
                ],
            )?;
            pos_x = Number((u.number(u.get(direction, "x")?)) * (u.number(u.get(this, "radius")?)));
            pos_y = Number(u.number(u.plus(
                Number(-(u.number(u.get(this, "radius")?))),
                Number((-(u.number(u.get(direction, "y")?))) * (u.number(u.get(this, "radius")?))),
            )));
            u.set(renderer, "x", pos_x)?;
            u.set(renderer, "y", pos_y)?;
            angle = Number(f64::from(u.int(u.plus(angle, angle_step))));
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "SET_TINT",
            u.construct(
                u.class("ColorTransform")?,
                &[
                    Number(
                        (f64::from(
                            u.int(Number(f64::from((6061383_i32).wrapping_shr(16_i32 as u32))))
                                & 255_i32,
                        )) / (255.0),
                    ),
                    Number(
                        (f64::from(
                            u.int(Number(f64::from((6061383_i32).wrapping_shr(8_i32 as u32))))
                                & 255_i32,
                        )) / (255.0),
                    ),
                    Number((f64::from(6061383_i32 & 255_i32)) / (255.0)),
                    Number(1.0),
                    Number(
                        (f64::from(
                            u.int(Number(f64::from((6061383_i32).wrapping_shr(16_i32 as u32))))
                                & 255_i32,
                        )) * (0.35),
                    ),
                    Number(
                        (f64::from(
                            u.int(Number(f64::from((6061383_i32).wrapping_shr(8_i32 as u32))))
                                & 255_i32,
                        )) * (0.35),
                    ),
                    Number((f64::from(6061383_i32 & 255_i32)) * (0.35)),
                ],
            )?,
        )?;
        u.set(this, "PLAIN", u.construct(u.class("ColorTransform")?, &[])?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "radius", Number(41.0))?;
        u.set(this, "_renderers", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.controls.StatusIndicator", &[])?;
        Ok(Undefined)
    }
}

pub mod tree_emblem {
    use super::*;
    pub const TREE_EMBLEM: Panel = Panel {
        name: "survarium.char.TreeEmblem",
        base: "Object",
        interfaces: &[],
        shared: &[Field("BITMAPS", Kind::Reference), Method("fitted", fitted)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn fitted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tree = Number(f64::from(u.int(Value::arg(args, 0))));
        let box_ = Value::arg(args, 1);
        let tint = Value::arg(args, 2);

        let image = u.construct(
            u.class("Bitmap")?,
            &[
                u.cast(
                    u.construct(
                        u.cast(u.at(u.get(this, "BITMAPS")?, tree)?, u.class("Class")?),
                        &[],
                    )?,
                    u.class("BitmapData")?,
                ),
                u.text("auto"),
                Flag(true),
            ],
        )?;
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number((u.number(u.get(box_, "width")?)) / (u.number(u.get(image, "width")?))),
                Number((u.number(u.get(box_, "height")?)) / (u.number(u.get(image, "height")?))),
            ],
        )?));
        u.set(image, "scaleX", u.set(image, "scaleY", scale)?)?;
        u.set(
            image,
            "x",
            u.plus(
                u.get(box_, "x")?,
                Number(
                    ((u.number(u.get(box_, "width")?)) - (u.number(u.get(image, "width")?)))
                        / (2.0),
                ),
            ),
        )?;
        u.set(
            image,
            "y",
            u.plus(
                u.get(box_, "y")?,
                Number(
                    ((u.number(u.get(box_, "height")?)) - (u.number(u.get(image, "height")?)))
                        / (2.0),
                ),
            ),
        )?;
        u.set(u.get(image, "transform")?, "colorTransform", tint)?;
        u.set(image, "name", u.plus(u.text("tree"), tree))?;
        Ok(image)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "BITMAPS",
            u.record(&[
                ("3", u.class("SkillTreeEmblem3")?),
                ("4", u.class("SkillTreeEmblem4")?),
                ("5", u.class("SkillTreeEmblem5")?),
            ]),
        )?;
        Ok(Undefined)
    }
}
