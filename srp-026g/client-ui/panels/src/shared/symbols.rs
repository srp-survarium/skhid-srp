use super::*;

pub mod inspection {
    use super::*;
    pub const INSPECTION: Panel = Panel {
        name: "Inspection",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("roomControls", room_controls),
            Method("controls", controls),
            Method("finishInput", finish_input),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn room_controls(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let domain = Value::arg(args, 1);
        let add = Value::arg(args, 2);

        let mut button: Value;
        let mut key: Value;
        if !(u.has(u.text("numChildren"), box_)) {
            return Ok(Undefined);
        }
        let labels = u.record(&[
            ("st_srp_rooms_new", u.text("RoomNew")),
            ("st_srp_rooms_back", u.text("RoomBack")),
            ("st_srp_rooms_all", u.text("RoomAll")),
            ("st_srp_rooms_nothing", u.text("RoomClear")),
            ("st_srp_rooms_create", u.text("RoomCreate")),
            ("st_srp_rooms_join", u.text("RoomJoin")),
            ("st_srp_rooms_leave", u.text("RoomLeave")),
            ("st_srp_rooms_start_match", u.text("RoomStart")),
            ("st_srp_rooms_join_match", u.text("RoomJoinMatch")),
        ]);
        let words = u.send(
            domain,
            "getDefinition",
            &[u.text("survarium.data.LocalizationData")],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(box_, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            button = u.send(box_, "getChildAt", &[i])?;
            if u.is(button, u.class("TextField")?) {
                if u.equals(u.get(button, "type")?, u.text("input")) {
                    u.call(add, &[u.text("RoomInput"), button])?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if ((!(u.has(u.text("label"), button))) || (!(u.has(u.text("enabled"), button))))
                || (!(u.truth(u.get(button, "enabled")?)))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            {
                let iteration_values = labels;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    key = u.coerce(key_of, Kind::String);
                    if u.get(button, "label")? == u.send(words, "getName", &[key])? {
                        u.call(add, &[u.at(labels, key)?, button])?;
                    }
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn controls_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let slot = u.coerce(Value::arg(args, 0), Kind::String);
        let display = Value::arg(args, 1);

        if (!(u.truth(display))) || (!(u.truth(u.get(display, "stage")?))) {
            return Ok(Flag(false));
        }
        let mut item = display;
        while !u.equals(item, u.path(outer, &["document", "stage"])?) {
            u.iteration()?;
            if ((!(u.truth(item))) || (!(u.truth(u.get(item, "visible")?))))
                || (u.compare(u.get(item, "alpha")?, Number(0.0), Comparison::LessEqual))
            {
                return Ok(Flag(false));
            }
            item = u.get(item, "parent")?;
        }
        let r = u.send(
            display,
            "getBounds",
            &[u.path(outer, &["document", "stage"])?],
        )?;
        let x = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[u.plus(
                u.get(r, "x")?,
                Number((u.number(u.get(r, "width")?)) / (2.0)),
            )],
        )?)));
        let y = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[u.plus(
                u.get(r, "y")?,
                Number((u.number(u.get(r, "height")?)) / (2.0)),
            )],
        )?)));
        if ((((u.truth(u.send(r, "isEmpty", &[])?))
            || (u.compare(x, Number(0.0), Comparison::Less)))
            || (u.compare(y, Number(0.0), Comparison::Less)))
            || (u.compare(
                x,
                u.path(outer, &["document", "stage", "stageWidth"])?,
                Comparison::GreaterEqual,
            )))
            || (u.compare(
                y,
                u.path(outer, &["document", "stage", "stageHeight"])?,
                Comparison::GreaterEqual,
            ))
        {
            return Ok(Flag(false));
        }
        u.send(
            u.get(outer, "points")?,
            "push",
            &[u.list(&[
                slot,
                x,
                y,
                u.send(
                    r,
                    "contains",
                    &[
                        u.path(outer, &["document", "stage", "mouseX"])?,
                        u.path(outer, &["document", "stage", "mouseY"])?,
                    ],
                )?,
            ])],
        )?;
        Ok(Flag(true))
    }

    fn controls_callback_2(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let page = Value::arg(args, 0);
        let names = Value::arg(args, 1);
        let selected = u.coerce(Value::arg(args, 2), Kind::String);

        let mut tab: Value;
        if (!(u.truth(page))) || (!(u.truth(u.get(page, "dataProvider")?))) {
            return Ok(Undefined);
        }
        let mut n = Number(0.0);
        while (u.compare(n, u.get(names, "length")?, Comparison::Less))
            && (u.compare(
                n,
                u.path(page, &["dataProvider", "length"])?,
                Comparison::Less,
            ))
        {
            u.iteration()?;
            tab = u.send(page, "getButtonAt", &[n])?;
            if !(u.truth(tab)) {
                n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
                continue;
            }
            if u.truth(u.get(tab, "enabled")?) {
                u.send(outer, "add", &[u.at(names, n)?, tab])?;
            }
            if u.equals(u.get(page, "selectedIndex")?, n) {
                u.send(outer, "add", &[selected, tab])?;
            }
            n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn controls(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("document", Value::arg(args, 0)),
            ("points", Null),
            ("add", Null),
        ]);
        let mut bar: Value;
        let mut i: Value;

        let context: Value;
        let board: Value;
        let row_menu: Value;
        let mut popup_menu: Value;
        let row_actions: Value;
        let words: Value;
        let mut j: Value;
        let mut option: Value;
        let mut caption: Value;
        let mut action_key: Value;
        let profiles: Value;
        let mut hud_panel: Value;
        let player_button: Value;
        let camera: Value;
        let modal: Value;
        let settings: Value;
        let content: Value;
        let language: Value;
        let stage: Value;
        let canvas: Value;
        let popup: Value;
        let keys: Value;
        let mut panel: Value;
        let body: Value;
        let resolution: Value;
        let top: Value;
        let rooms: Value;
        let chats: Value;
        let tabs_parent: Value;
        let mut window: Value;
        let mut history: Value;
        let mut lines: Value;
        let mut from: Value;
        let mut c: Value;
        let mut glyph: Value;
        let mut name: Value;
        let inventory: Value;
        let desk: Value;
        let drag: Value;
        let entry: Value;
        let slots: Value;
        let paper: Value;
        let mut index: Value;
        let mut held: Value;
        let list: Value;
        let mut renderer: Value;
        let menu: Value;
        let language_data: Value;
        let entries: Value;
        let mut key: Value;
        let mut label: Value;
        let workshop: Value;
        let container: Value;
        let arrow: Value;
        let mut child: Value;
        let parts: Value;
        let mut part: Value;
        let sandbox: Value;
        u.set(scope, "points", u.list(&[]))?;
        u.set(scope, "add", u.bind(scope, controls_callback))?;
        let domain = u.get(u.class("ApplicationDomain")?, "currentDomain")?;
        let tabs = u.bind(scope, controls_callback_2);
        if u.has(u.text("show_artefact_offer"), u.get(scope, "document")?) {
            context = u.path(scope, &["document", "contextInfo"])?;
            if ((((u.truth(context)) && (u.truth(u.get(context, "visible")?)))
                && (u.truth(u.get(context, "contextText")?)))
                && (u.truth(u.path(context, &["contextText", "length"])?)))
                && (u.path(context, &["contextText", "text"])?
                    == u.send(
                        u.send(
                            domain,
                            "getDefinition",
                            &[u.text("survarium.data.LocalizationData")],
                        )?,
                        "format",
                        &[u.text("st_srp_desk_change"), u.text("")],
                    )?)
            {
                u.send(scope, "add", &[u.text("DeskPrompt"), context])?;
            }
            board = u.path(scope, &["document", "player_list"])?;
            if u.truth(u.send(scope, "add", &[u.text("Scoreboard"), board])?) {
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("AllyRow"),
                        u.send(
                            u.path(board, &["players", "team1list"])?,
                            "getRendererAt",
                            &[Number(0.0)],
                        )?,
                    ],
                )?;
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("EnemyRow"),
                        u.send(
                            u.path(board, &["players", "team2list"])?,
                            "getRendererAt",
                            &[Number(0.0)],
                        )?,
                    ],
                )?;
                row_menu = u.cast(
                    u.send(
                        domain,
                        "getDefinition",
                        &[u.text("survarium.controls.PlayerRowMenu")],
                    )?,
                    u.class("Class")?,
                );
                i = Number(0.0);
                while u.compare(i, u.get(board, "numChildren")?, Comparison::Less) {
                    u.iteration()?;
                    popup_menu = u.send(board, "getChildAt", &[i])?;
                    if (!(u.is(popup_menu, row_menu)))
                        || (!(u.truth(u.get(popup_menu, "visible")?)))
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                        continue;
                    }
                    if u.equals(u.get(popup_menu, "state")?, u.get(row_menu, "TOLD")?) {
                        u.send(scope, "add", &[u.text("RowReply"), popup_menu])?;
                        break;
                    }
                    if !u.equals(u.get(popup_menu, "state")?, u.get(row_menu, "OPEN")?) {
                        break;
                    }
                    row_actions = u.record(&[
                        ("st_srp_hud_add_friend", u.text("AddFriend")),
                        ("st_srp_hud_mute_hide", u.text("MuteChat")),
                        ("st_srp_hud_mute_mask", u.text("MaskChat")),
                        ("st_srp_hud_unmute", u.text("UnmuteChat")),
                        ("st_srp_hud_voice_mute", u.text("MuteVoice")),
                        ("st_srp_hud_voice_unmute", u.text("UnmuteVoice")),
                    ]);
                    words = u.send(
                        domain,
                        "getDefinition",
                        &[u.text("survarium.data.LocalizationData")],
                    )?;
                    j = Number(0.0);
                    while u.compare(j, u.get(popup_menu, "numChildren")?, Comparison::Less) {
                        u.iteration()?;
                        option = u.send(popup_menu, "getChildAt", &[j])?;
                        if !(u.truth(u.get(option, "numChildren")?)) {
                            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                            continue;
                        }
                        caption = u.cast(
                            u.send(option, "getChildAt", &[Number(0.0)])?,
                            u.class("TextField")?,
                        );
                        {
                            let iteration_values = row_actions;
                            for key_of in u.keys(iteration_values)? {
                                u.iteration()?;
                                action_key = u.coerce(key_of, Kind::String);
                                if (u.truth(caption))
                                    && (u.get(caption, "text")?
                                        == u.send(words, "getName", &[action_key])?)
                                {
                                    u.send(
                                        scope,
                                        "add",
                                        &[u.at(row_actions, action_key)?, option],
                                    )?;
                                }
                            }
                        }
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    }
                    break;
                }
            }
            if (((u.truth(u.path(scope, &["document", "chat"])?))
                && (u.truth(u.path(scope, &["document", "chat", "text_inpput"])?)))
                && (u.truth(u.path(scope, &["document", "stage", "focus"])?)))
                && (u.path(scope, &["document", "stage", "focus"])?
                    == u.path(scope, &["document", "chat", "text_inpput", "textField"])?)
            {
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("ChatInput"),
                        u.path(scope, &["document", "chat", "text_inpput"])?,
                    ],
                )?;
            }
            profiles = u.cast(
                u.send(domain, "getDefinition", &[u.text("HUDProfileSelector")])?,
                u.class("Class")?,
            );
            i = Number(0.0);
            while u.compare(
                i,
                u.path(scope, &["document", "numChildren"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                hud_panel = u.send(u.get(scope, "document")?, "getChildAt", &[i])?;
                if u.is(hud_panel, profiles) {
                    if u.truth(u.send(scope, "add", &[u.text("KitSelector"), hud_panel])?) {
                        u.call(
                            tabs,
                            &[
                                u.path(hud_panel, &["profileSelector", "tabPage"])?,
                                u.list(&[
                                    u.text("FirstKit"),
                                    u.text("SecondKit"),
                                    u.text("ThirdKit"),
                                ]),
                                u.text("SelectedKit"),
                            ],
                        )?;
                    }
                    break;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            return u.get(scope, "points");
        }
        if (u.has(u.text("playersBar"), u.get(scope, "document")?))
            && (u.has(u.text("freeViewButton"), u.get(scope, "document")?))
        {
            bar = u.path(scope, &["document", "playersBar"])?;
            if ((u.truth(bar)) && (u.truth(u.get(bar, "dataProvider")?)))
                && (u.compare(
                    u.path(bar, &["dataProvider", "length"])?,
                    Number(2.0),
                    Comparison::GreaterEqual,
                ))
            {
                player_button = u.send(bar, "getButtonAt", &[Number(1.0)])?;
                if u.truth(player_button) {
                    u.send(
                        scope,
                        "add",
                        &[u.text("FirstPerson"), u.get(player_button, "btnFirstView")?],
                    )?;
                    u.send(
                        scope,
                        "add",
                        &[u.text("ThirdPerson"), u.get(player_button, "btnThirdView")?],
                    )?;
                }
            }
            u.send(
                scope,
                "add",
                &[
                    u.text("FreeView"),
                    u.path(scope, &["document", "freeViewButton"])?,
                ],
            )?;
            camera = u.path(scope, &["document", "btn_camera"])?;
            if (u.truth(camera))
                && (u.compare(
                    u.get(camera, "numChildren")?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("SmoothCamera"),
                        u.send(camera, "getChildAt", &[Number(0.0)])?,
                    ],
                )?;
            }
            u.send(
                scope,
                "add",
                &[
                    u.text("PlayPause"),
                    u.path(scope, &["document", "btn_play"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("NextFrame"),
                    u.path(scope, &["document", "btn_next_frame"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("PreviousFrame"),
                    u.path(scope, &["document", "btn_previous_frame"])?,
                ],
            )?;
            return u.get(scope, "points");
        }
        if ((u.has(u.text("action_select"), u.get(scope, "document")?))
            || (u.has(u.text("topMenu"), u.get(scope, "document")?)))
            || (u.has(u.text("sign_in_btn"), u.get(scope, "document")?))
        {
            modal = u.send(
                u.send(
                    domain,
                    "getDefinition",
                    &[u.text("scaleform.gfx.FocusManager")],
                )?,
                "getModalClip",
                &[],
            )?;
            if ((u.truth(modal)) && (u.has(u.text("textFieldAction"), modal)))
                && (u.truth(u.send(scope, "add", &[u.text("BindPrompt"), modal])?))
            {
                return u.get(scope, "points");
            }
            if ((u.truth(modal)) && (u.has(u.text("btnAccept"), modal)))
                && (u.has(u.text("btnCancel"), modal))
            {
                if (u.has(u.text("sign_in_btn"), u.get(scope, "document")?))
                    && (u.has(u.text("scrollBar"), modal))
                {
                    u.send(
                        scope,
                        "add",
                        &[u.text("TermsText"), u.get(modal, "textField")?],
                    )?;
                    u.send(
                        scope,
                        "add",
                        &[
                            if u.truth(u.path(modal, &["btnAccept", "enabled"])?) {
                                u.text("Confirm")
                            } else {
                                u.text("ReadToEnd")
                            },
                            u.get(modal, "btnAccept")?,
                        ],
                    )?;
                } else {
                    u.send(
                        scope,
                        "add",
                        &[u.text("Confirm"), u.get(modal, "btnAccept")?],
                    )?;
                }
                u.send(
                    scope,
                    "add",
                    &[u.text("Cancel"), u.get(modal, "btnCancel")?],
                )?;
                return u.get(scope, "points");
            }
        }
        if u.has(u.text("sign_in_btn"), u.get(scope, "document")?) {
            u.send(
                scope,
                "add",
                &[
                    u.text("SignIn"),
                    u.path(scope, &["document", "sign_in_btn"])?,
                ],
            )?;
            return u.get(scope, "points");
        }
        if u.has(u.text("action_select"), u.get(scope, "document")?) {
            settings = u.path(scope, &["document", "settings_window"])?;
            if (u.truth(settings)) && (u.truth(u.get(settings, "visible")?)) {
                u.send(
                    scope,
                    "add",
                    &[u.text("CloseSettings"), u.get(settings, "btn_close")?],
                )?;
                bar = u.get(settings, "tabs")?;
                if (u.truth(bar)) && (u.truth(u.get(bar, "dataProvider")?)) {
                    i = Number(0.0);
                    while (u.compare(i, Number(4.0), Comparison::Less))
                        && (u.compare(
                            i,
                            u.path(bar, &["dataProvider", "length"])?,
                            Comparison::Less,
                        ))
                    {
                        u.iteration()?;
                        u.send(
                            scope,
                            "add",
                            &[
                                u.at(
                                    u.list(&[
                                        u.text("GameplayTab"),
                                        u.text("ControlsTab"),
                                        u.text("VideoTab"),
                                        u.text("AudioTab"),
                                    ]),
                                    i,
                                )?,
                                u.send(bar, "getButtonAt", &[i])?,
                            ],
                        )?;
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                    }
                }
                content = u.get(settings, "settings_content")?;
                if ((((u.truth(content))
                    && (u.equals(u.get(content, "currentFrame")?, Number(1.0))))
                    && (u.has(u.text("_no_in_batle"), content)))
                    && (u.truth(u.get(content, "_no_in_batle")?)))
                    && (u.truth(u.path(content, &["_no_in_batle", "enabled"])?))
                {
                    u.send(
                        scope,
                        "add",
                        &[u.text("HideChat"), u.get(content, "_no_in_batle")?],
                    )?;
                }
                u.send(
                    scope,
                    "add",
                    &[u.text("CancelSettings"), u.get(settings, "btn_cancel")?],
                )?;
                if (u.truth(u.get(settings, "btn_accept")?))
                    && (u.truth(u.path(settings, &["btn_accept", "enabled"])?))
                {
                    u.send(
                        scope,
                        "add",
                        &[u.text("ApplySettings"), u.get(settings, "btn_accept")?],
                    )?;
                }
                if (u.truth(content)) && (u.equals(u.get(content, "currentFrame")?, Number(1.0))) {
                    language = u.send(content, "getChildByName", &[u.text("_srp_language")])?;
                    if (((u.truth(language)) && (u.truth(u.get(language, "enabled")?)))
                        && (u.truth(u.send(scope, "add", &[u.text("Language"), language])?)))
                        && (u.truth(u.get(language, "selected")?))
                    {
                        stage = u.path(scope, &["document", "stage"])?;
                        canvas = u.send(
                            stage,
                            "getChildAt",
                            &[Number((u.number(u.get(stage, "numChildren")?)) - (1.0))],
                        )?;
                        if (u.has(u.text("numChildren"), canvas))
                            && (u.truth(u.get(canvas, "numChildren")?))
                        {
                            popup = u.send(
                                canvas,
                                "getChildAt",
                                &[Number((u.number(u.get(canvas, "numChildren")?)) - (1.0))],
                            )?;
                            if (((u.has(u.text("focusTarget"), popup))
                                && (u.get(popup, "focusTarget")? == language))
                                && (u.has(u.text("getRendererAt"), popup)))
                                && (u.truth(u.get(popup, "dataProvider")?))
                            {
                                i = Number(0.0);
                                while (u.compare(i, Number(2.0), Comparison::Less))
                                    && (u.compare(
                                        i,
                                        u.path(popup, &["dataProvider", "length"])?,
                                        Comparison::Less,
                                    ))
                                {
                                    u.iteration()?;
                                    u.send(
                                        scope,
                                        "add",
                                        &[
                                            if u.equals(i, Number(0.0)) {
                                                u.text("FirstLanguage")
                                            } else {
                                                u.text("SecondLanguage")
                                            },
                                            u.send(popup, "getRendererAt", &[i])?,
                                        ],
                                    )?;
                                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                                }
                            }
                        }
                    }
                }
                if (u.truth(content)) && (u.equals(u.get(content, "currentFrame")?, Number(2.0))) {
                    keys = u.send(settings, "getChildByName", &[u.text("_srp_keys_window")])?;
                    if (u.truth(keys)) && (u.truth(u.get(keys, "visible")?)) {
                        panel =
                            u.send(keys, "getChildByName", &[u.text("_srp_keys_window_panel")])?;
                        if u.truth(panel) {
                            u.send(
                                scope,
                                "add",
                                &[
                                    u.text("CloseBindings"),
                                    u.send(
                                        panel,
                                        "getChildByName",
                                        &[u.text("_srp_keys_window_close")],
                                    )?,
                                ],
                            )?;
                            body = u.send(
                                panel,
                                "getChildByName",
                                &[u.text("_srp_keys_window_body")],
                            )?;
                            if u.truth(body) {
                                u.send(
                                    scope,
                                    "add",
                                    &[
                                        u.text("JumpBinding"),
                                        u.send(
                                            body,
                                            "getChildByName",
                                            &[u.text("_srp_keys_window_row_4")],
                                        )?,
                                    ],
                                )?;
                            }
                        }
                    } else {
                        u.send(
                            scope,
                            "add",
                            &[
                                u.text("Bindings"),
                                u.send(content, "getChildByName", &[u.text("_srp_keys_button")])?,
                            ],
                        )?;
                    }
                }
                if ((u.truth(content)) && (u.equals(u.get(content, "currentFrame")?, Number(3.0))))
                    && (u.has(u.text("_fscr_resolution"), content))
                {
                    let effects = u.path(settings, &["_renderer", "effects"])?;
                    if !effects.missing() {
                        u.send(
                            scope,
                            "add",
                            &[u.text("ExtraEffects"), u.get(effects, "button")?],
                        )?;
                        for (name, row) in [
                            ("ToneMapping", "srp_tone_mapping_row"),
                            ("HdrOutput", "srp_hdr_output_row"),
                        ] {
                            let item =
                                u.send(u.get(effects, "panel")?, "getChildByName", &[u.text(row)])?;
                            if !item.missing() && u.truth(u.get(item, "ready")?) {
                                u.send(scope, "add", &[u.text(name), u.get(item, "picker")?])?;
                            }
                        }
                    }
                    resolution = u.get(content, "_fscr_resolution")?;
                    if (u.truth(resolution)) && (u.truth(u.get(resolution, "enabled")?)) {
                        if (u.truth(u.get(resolution, "prevBtn")?))
                            && (u.truth(u.path(resolution, &["prevBtn", "enabled"])?))
                        {
                            u.send(
                                scope,
                                "add",
                                &[u.text("PreviousResolution"), u.get(resolution, "prevBtn")?],
                            )?;
                        }
                        if (u.truth(u.get(resolution, "nextBtn")?))
                            && (u.truth(u.path(resolution, &["nextBtn", "enabled"])?))
                        {
                            u.send(
                                scope,
                                "add",
                                &[u.text("NextResolution"), u.get(resolution, "nextBtn")?],
                            )?;
                        }
                    }
                }
            }
            bar = u.path(scope, &["document", "action_select", "menu_buttons"])?;
            if (u.truth(bar)) && (u.truth(u.get(bar, "dataProvider")?)) {
                i = Number(0.0);
                while u.compare(
                    i,
                    u.path(bar, &["dataProvider", "length"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    'choice1: {
                        let case_value = u.get(u.at(u.get(bar, "dataProvider")?, i)?, "action")?;
                        let choice = if case_value == u.text("back") {
                            0
                        } else if case_value == u.text("settings") {
                            1
                        } else if case_value == u.text("exit_to_os") {
                            2
                        } else if case_value == u.text("leave_match") {
                            3
                        } else {
                            4
                        };
                        if choice == 0 {
                            u.send(
                                scope,
                                "add",
                                &[u.text("Back"), u.send(bar, "getButtonAt", &[i])?],
                            )?;
                            break 'choice1;
                        }
                        if choice <= 1 {
                            u.send(
                                scope,
                                "add",
                                &[u.text("Options"), u.send(bar, "getButtonAt", &[i])?],
                            )?;
                            break 'choice1;
                        }
                        if choice <= 2 {
                            u.send(
                                scope,
                                "add",
                                &[u.text("Quit"), u.send(bar, "getButtonAt", &[i])?],
                            )?;
                            break 'choice1;
                        }
                        if choice <= 3 {
                            u.send(
                                scope,
                                "add",
                                &[u.text("Leave"), u.send(bar, "getButtonAt", &[i])?],
                            )?;
                            break 'choice1;
                        }
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        if (u.has(u.text("topMenu"), u.get(scope, "document")?))
            && (u.truth(u.path(scope, &["document", "topMenu"])?))
        {
            if (u.truth(u.path(scope, &["document", "victory_screen"])?))
                && (u.truth(u.send(
                    scope,
                    "add",
                    &[
                        u.text("CloseResults"),
                        u.path(scope, &["document", "victory_screen", "btn_close"])?,
                    ],
                )?))
            {
                return u.get(scope, "points");
            }
            u.send(
                scope,
                "add",
                &[
                    u.text("Settings"),
                    u.path(scope, &["document", "statusPanel", "btn_settings"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Power"),
                    u.path(scope, &["document", "statusPanel", "btn_off"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Inventory"),
                    u.path(scope, &["document", "topMenu", "inventoryTab"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Shop"),
                    u.send(
                        u.path(scope, &["document", "topMenu"])?,
                        "getRenderer",
                        &[u.path(scope, &["document", "topMenu", "SHOP_INDEX"])?],
                    )?,
                ],
            )?;
            top = u.path(scope, &["document", "topMenu"])?;
            u.send(
                scope,
                "add",
                &[u.text("Character"), u.get(top, "skillsTab")?],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Clan"),
                    u.send(top, "getRenderer", &[u.get(top, "CLAN_INDEX")?])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Rooms"),
                    u.send(top, "getRenderer", &[u.get(top, "MAP_INDEX")?])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("Players"),
                    u.send(top, "getRenderer", &[u.get(top, "RANK_INDEX")?])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[u.text("Missions"), u.get(top, "questButton")?],
            )?;
            if u.truth(u.path(scope, &["document", "profileSelector"])?) {
                u.call(
                    tabs,
                    &[
                        u.path(scope, &["document", "profileSelector", "tabPage"])?,
                        u.list(&[u.text("FirstKit"), u.text("SecondKit"), u.text("ThirdKit")]),
                        u.text("SelectedKit"),
                    ],
                )?;
            }
            if (u.truth(u.path(scope, &["document", "charWindow"])?))
                && (u.truth(u.path(scope, &["document", "charWindow", "visible"])?))
            {
                u.call(
                    tabs,
                    &[
                        u.path(scope, &["document", "charWindow", "skillsTabPage"])?,
                        u.list(&[
                            u.text("FirstSkill"),
                            u.text("SecondSkill"),
                            u.text("ThirdSkill"),
                            u.text("FourthSkill"),
                            u.text("FifthSkill"),
                        ]),
                        u.text("SelectedSkill"),
                    ],
                )?;
            }
            u.send(
                scope,
                "add",
                &[
                    u.text("PlayersWindow"),
                    u.path(scope, &["document", "ranking"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("ClanWindow"),
                    u.path(scope, &["document", "clanWindow"])?,
                ],
            )?;
            u.send(
                scope,
                "add",
                &[
                    u.text("MissionsWindow"),
                    u.path(scope, &["document", "questWindow"])?,
                ],
            )?;
            if u.truth(u.send(
                domain,
                "hasDefinition",
                &[u.text("survarium.rooms.RoomsWindow")],
            )?) {
                rooms = u.get(
                    u.send(
                        domain,
                        "getDefinition",
                        &[u.text("survarium.rooms.RoomsWindow")],
                    )?,
                    "me",
                )?;
                if (((u.truth(rooms)) && (u.truth(u.get(rooms, "shown")?)))
                    && (u.compare(
                        u.get(rooms, "numChildren")?,
                        Number(1.0),
                        Comparison::Greater,
                    )))
                    && (u.truth(u.send(
                        scope,
                        "add",
                        &[
                            u.text("RoomsWindow"),
                            u.send(rooms, "getChildAt", &[Number(0.0)])?,
                        ],
                    )?))
                {
                    u.send(
                        this,
                        "roomControls",
                        &[
                            u.send(rooms, "getChildAt", &[Number(1.0)])?,
                            domain,
                            u.get(scope, "add")?,
                        ],
                    )?;
                }
            }
            if u.truth(u.send(
                domain,
                "hasDefinition",
                &[u.text("survarium.controls.SrvContextMenu")],
            )?) {
                context = u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.controls.SrvContextMenu")],
                )?;
                if u.truth(u.get(context, "visisble")?) {
                    u.send(
                        scope,
                        "add",
                        &[u.text("ContextMenu"), u.send(context, "getInstance", &[])?],
                    )?;
                }
            }
            if u.truth(u.path(scope, &["document", "bottom_panel"])?) {
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("Friends"),
                        u.path(scope, &["document", "bottom_panel", "btnFriends"])?,
                    ],
                )?;
                u.send(
                    scope,
                    "add",
                    &[
                        u.text("Notifications"),
                        u.path(scope, &["document", "bottom_panel", "btnShowLogList"])?,
                    ],
                )?;
                chats = u.path(scope, &["document", "bottom_panel", "tabsBar"])?;
                if ((u.truth(chats)) && (u.truth(u.get(chats, "dataProvider")?)))
                    && (u.compare(
                        u.path(chats, &["dataProvider", "length"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                {
                    u.send(
                        scope,
                        "add",
                        &[
                            u.text("ChatTab"),
                            u.send(chats, "getButtonAt", &[Number(0.0)])?,
                        ],
                    )?;
                }
            }
            if (u.truth(u.path(scope, &["document", "chat"])?))
                && (u.truth(u.path(scope, &["document", "chat", "parent"])?))
            {
                tabs_parent = u.path(scope, &["document", "chat", "parent"])?;
                i = Number(f64::from(u.int(Number(
                    (u.number(u.get(tabs_parent, "numChildren")?)) - (1.0),
                ))));
                while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
                    u.iteration()?;
                    window = u.send(tabs_parent, "getChildAt", &[i])?;
                    if (!(u.has(u.text("text_chat"), window)))
                        || (!(u.truth(u.get(window, "visible")?)))
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                        continue;
                    }
                    if u.truth(u.get(window, "text_inpput")?) {
                        u.send(
                            scope,
                            "add",
                            &[
                                u.text("ChatField"),
                                u.path(window, &["text_inpput", "textField"])?,
                            ],
                        )?;
                    }
                    history = u.get(window, "text_chat")?;
                    lines = if u.truth(history) {
                        u.get(history, "textField")?
                    } else {
                        Null
                    };
                    if (u.truth(lines)) && (u.truth(u.get(lines, "length")?)) {
                        from = Number(f64::from(u.int(u.send(
                            lines,
                            "getLineOffset",
                            &[Number((u.number(u.get(lines, "scrollV")?)) - (1.0))],
                        )?)));
                        c = Number(f64::from(u.int(from)));
                        while (u.compare(c, u.get(lines, "length")?, Comparison::Less))
                            && (u.compare(c, u.plus(from, Number(400.0)), Comparison::Less))
                        {
                            u.iteration()?;
                            glyph = if u.truth(u.get(
                                u.send(lines, "getTextFormat", &[c, u.plus(c, Number(1.0))])?,
                                "url",
                            )?) {
                                u.send(lines, "getCharBoundaries", &[c])?
                            } else {
                                Null
                            };
                            if !(u.truth(glyph)) {
                                c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
                                continue;
                            }
                            name = u.send(
                                lines,
                                "localToGlobal",
                                &[u.construct(
                                    u.class("Point")?,
                                    &[
                                        u.plus(
                                            u.get(glyph, "x")?,
                                            Number((u.number(u.get(glyph, "width")?)) / (2.0)),
                                        ),
                                        u.plus(
                                            u.get(glyph, "y")?,
                                            Number((u.number(u.get(glyph, "height")?)) / (2.0)),
                                        ),
                                    ],
                                )?],
                            )?;
                            u.send(
                                u.get(scope, "points")?,
                                "push",
                                &[u.list(&[
                                    u.text("ChatName"),
                                    u.send(u.class("Math")?, "round", &[u.get(name, "x")?])?,
                                    u.send(u.class("Math")?, "round", &[u.get(name, "y")?])?,
                                    Flag(false),
                                ])],
                            )?;
                            break;
                        }
                    }
                    if ((((u.truth(history)) && (u.truth(u.get(history, "textField")?)))
                        && (u.compare(
                            u.path(history, &["textField", "maxScrollV"])?,
                            Number(1.0),
                            Comparison::Greater,
                        )))
                        && (u.equals(
                            u.get(history, "position")?,
                            u.path(history, &["textField", "scrollV"])?,
                        )))
                        && (u.truth(u.send(
                            scope,
                            "add",
                            &[
                                if u.equals(
                                    u.get(history, "position")?,
                                    u.path(history, &["textField", "maxScrollV"])?,
                                ) {
                                    u.text("ChatLatest")
                                } else {
                                    u.text("ChatHistory")
                                },
                                u.get(history, "textField")?,
                            ],
                        )?))
                    {
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                }
            }
            panel = u.path(scope, &["document", "statusPanel"])?;
            u.send(
                scope,
                "add",
                &[u.text("MatchSettings"), u.get(panel, "dropDownButton")?],
            )?;
            // Revision 116 opens a bot room from this button. Its
            // selected flag is always false, including while creating.
            let settings = u.get(panel, "matchSettings")?;
            if !settings.missing() {
                let bots = u.get(settings, "checkBoxBots")?;
                if !bots.missing() && u.truth(u.get(bots, "enabled")?) {
                    u.send(scope, "add", &[u.text("VersusBots"), bots])?;
                }
            }
            inventory = u.path(scope, &["document", "inventory_list"])?;
            desk = if u.truth(u.send(
                domain,
                "hasDefinition",
                &[u.text("survarium.range.DeskMode")],
            )?) {
                u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.range.DeskMode")],
                )?
            } else {
                Null
            };
            if ((u.truth(inventory)) && (u.truth(u.get(inventory, "visible")?)))
                && (u.truth(u.get(inventory, "itemsTileList")?))
            {
                if (u.truth(desk)) && (u.truth(u.get(desk, "listing")?)) {
                    u.send(scope, "add", &[u.text("DeskList"), inventory])?;
                }
                drag = u.send(
                    domain,
                    "getDefinition",
                    &[u.text("scaleform.clik.managers.DragManager")],
                )?;
                if u.truth(u.send(drag, "inDrag", &[])?) {
                    u.send(
                        scope,
                        "add",
                        &[u.text("DragIcon"), u.send(drag, "getDragCanvas", &[])?],
                    )?;
                }
                entry = u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.range.RangeEntry")],
                )?;
                slots = u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.constants.ProfileSlot")],
                )?;
                paper = u.path(scope, &["document", "player_profile", "paperDoll"])?;
                {
                    let iteration_values =
                        u.list(&[u.get(slots, "WEAPON_1")?, u.get(slots, "WEAPON_2")?]);
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        index = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                        held = u.send(paper, "getSlotAt", &[index])?;
                        if ((u.truth(held))
                            && (u.truth(u.send(entry, "offered", &[u.get(held, "data")?])?)))
                            && (u.truth(u.send(
                                scope,
                                "add",
                                &[u.text("Equipped"), u.cast(held, u.class("DisplayObject")?)],
                            )?))
                        {
                            break;
                        }
                    }
                }
                list = u.get(inventory, "itemsTileList")?;
                i = Number(0.0);
                while u.compare(i, Number(128.0), Comparison::Less) {
                    u.iteration()?;
                    renderer = u.send(list, "getRendererAt", &[i])?;
                    if !(u.truth(renderer)) {
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                        continue;
                    }
                    if (u.truth(u.send(entry, "offered", &[u.get(renderer, "data")?])?))
                        && (u.truth(u.send(
                            scope,
                            "add",
                            &[
                                u.text("Weapon"),
                                u.cast(renderer, u.class("DisplayObject")?),
                            ],
                        )?))
                    {
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
            menu = u.send(
                u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.controls.SrvContextMenu")],
                )?,
                "getInstance",
                &[],
            )?;
            if ((u.truth(menu)) && (u.truth(u.get(menu, "stage")?)))
                && (u.truth(u.get(menu, "contextList")?))
            {
                bar = u.path(menu, &["contextList", "list"])?;
                language_data = u.send(
                    domain,
                    "getDefinition",
                    &[u.text("survarium.data.LocalizationData")],
                )?;
                if (u.truth(bar)) && (u.truth(u.get(bar, "dataProvider")?)) {
                    entries = u.record(&[
                        ("st_srp_range_go", u.text("RangeEntry")),
                        ("scope_window_title", u.text("AttachmentsEntry")),
                        ("btn_upgrade_label", u.text("AppearanceEntry")),
                        ("btn_reroll_label", u.text("ModificationsEntry")),
                        ("craft", u.text("CraftEntry")),
                    ]);
                    {
                        let iteration_values = entries;
                        for key_of in u.keys(iteration_values)? {
                            u.iteration()?;
                            key = u.coerce(key_of, Kind::String);
                            label =
                                u.coerce(u.send(language_data, "getName", &[key])?, Kind::String);
                            if !(u.truth(label)) {
                                continue;
                            }
                            i = Number(0.0);
                            while u.compare(
                                i,
                                u.path(bar, &["dataProvider", "length"])?,
                                Comparison::Less,
                            ) {
                                u.iteration()?;
                                if u.get(u.at(u.get(bar, "dataProvider")?, i)?, "name")? == label {
                                    u.send(
                                        scope,
                                        "add",
                                        &[u.at(entries, key)?, u.send(bar, "getButtonAt", &[i])?],
                                    )?;
                                }
                                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                            }
                        }
                    }
                }
            }
            workshop = u.path(scope, &["document", "modifierWindow"])?;
            if ((u.truth(workshop)) && (u.truth(u.get(workshop, "visible")?)))
                && (u.truth(u.get(workshop, "stage")?))
            {
                u.send(
                    scope,
                    "add",
                    &[u.text("WorkshopCancel"), u.get(workshop, "btnCancel")?],
                )?;
                container = u.get(workshop, "container")?;
                arrow = u.cast(
                    u.send(
                        domain,
                        "getDefinition",
                        &[u.text("survarium.upgrade.PageArrow")],
                    )?,
                    u.class("Class")?,
                );
                if (u.truth(container)) && (u.truth(arrow)) {
                    i = Number(0.0);
                    while u.compare(i, u.get(container, "numChildren")?, Comparison::Less) {
                        u.iteration()?;
                        child = u.send(container, "getChildAt", &[i])?;
                        if ((u.is(child, arrow)) && (u.truth(u.get(child, "enabled")?)))
                            && (u.truth(u.send(scope, "add", &[u.text("PageArrow"), child])?))
                        {
                            break;
                        }
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                    }
                }
                parts = u.send(
                    u.list(&[
                        u.get(workshop, "camoSlot")?,
                        u.get(workshop, "secondSightSlot")?,
                        u.get(workshop, "muzzleSlot")?,
                        u.get(workshop, "gripSlot")?,
                    ]),
                    "concat",
                    &[u.get(workshop, "partSlots")?],
                )?;
                {
                    let iteration_values = parts;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        part = u.at(iteration_values, key_of)?;
                        if u.truth(u.send(scope, "add", &[u.text("AttachmentSlot"), part])?) {
                            break;
                        }
                    }
                }
                if !(u.truth(u.send(
                    scope,
                    "add",
                    &[u.text("AppearanceSlot"), u.get(workshop, "decalSlot")?],
                )?)) {
                    u.send(
                        scope,
                        "add",
                        &[u.text("AppearanceSlot"), u.get(workshop, "decalSlot2")?],
                    )?;
                }
                sandbox = u.get(workshop, "sandboxPanel")?;
                if (u.truth(sandbox)) && (u.truth(u.get(sandbox, "visible")?)) {
                    if u.truth(u.path(sandbox, &["goButton", "enabled"])?) {
                        u.send(
                            scope,
                            "add",
                            &[
                                if (u.truth(desk)) && (u.truth(u.get(desk, "fitting")?)) {
                                    u.text("DeskTake")
                                } else {
                                    u.text("RangeGo")
                                },
                                u.get(sandbox, "goButton")?,
                            ],
                        )?;
                    }
                    if u.truth(u.path(sandbox, &["resetButton", "enabled"])?) {
                        u.send(
                            scope,
                            "add",
                            &[u.text("RangeReset"), u.get(sandbox, "resetButton")?],
                        )?;
                    }
                    if u.truth(u.path(sandbox, &["picker", "nextRound", "enabled"])?) {
                        u.send(
                            scope,
                            "add",
                            &[
                                u.text("NextRound"),
                                u.path(sandbox, &["picker", "nextRound"])?,
                            ],
                        )?;
                    }
                    if u.truth(u.path(sandbox, &["picker", "prevRound", "enabled"])?) {
                        u.send(
                            scope,
                            "add",
                            &[
                                u.text("PreviousRound"),
                                u.path(sandbox, &["picker", "prevRound"])?,
                            ],
                        )?;
                    }
                }
            }
        }
        u.get(scope, "points")
    }

    fn finish_input(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let document = Value::arg(args, 0);

        let handler: Value;
        let focus = u.path(document, &["stage", "focus"])?;
        let control = if u.is(focus, u.class("TextField")?) {
            u.get(focus, "parent")?
        } else {
            focus
        };
        if ((!(u.truth(control))) || (!(u.has(u.text("textField"), control))))
            || (!(u.has(u.text("validateNow"), control)))
        {
            return Ok(Undefined);
        }
        let field = u.cast(u.get(control, "textField")?, u.class("TextField")?);
        if ((!(u.truth(field))) || (!u.equals(u.get(field, "parent")?, control)))
            || (!u.equals(u.get(field, "type")?, u.text("input")))
        {
            return Ok(Undefined);
        }
        if (focus != control) && (focus != field) {
            return Ok(Undefined);
        }
        if (((focus == field) && (u.has(u.text("focused"), control)))
            && (!(u.truth(u.get(control, "focused")?))))
            && (u.truth(u.get(control, "focusable")?))
        {
            handler = u.send(
                u.get(u.class("ApplicationDomain")?, "currentDomain")?,
                "getDefinition",
                &[u.text("scaleform.clik.managers.FocusHandler")],
            )?;
            u.send(u.send(handler, "getInstance", &[])?, "setFocus", &[control])?;
        }
        u.send(control, "validateNow", &[])?;
        if ((((u.path(document, &["stage", "focus"])? == control)
            && (u.get(field, "stage")? == u.get(document, "stage")?))
            && (u.truth(u.get(control, "visible")?)))
            && (u.truth(u.get(field, "visible")?)))
            && (u.equals(u.get(field, "type")?, u.text("input")))
        {
            u.set(u.get(document, "stage")?, "focus", field)?;
        }
        Ok(Undefined)
    }
}
