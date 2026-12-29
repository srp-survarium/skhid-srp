package
{
    import flash.external.ExternalInterface;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.events.MouseEvent;
    import flash.events.TextEvent;
    import flash.display.DisplayObject;
    import flash.geom.Matrix;
    import flash.geom.Point;
    import flash.geom.Rectangle;
    import flash.system.ApplicationDomain;
    import flash.text.TextField;
    import flash.utils.Dictionary;

    // The host can call ExternalInterface callbacks. The original executable
    // calls methods by path instead. Resolve the receiver afresh on each call,
    // so a child replaced by a timeline or a window is never retained here.
    public final class SkhidMoviePort
    {
        // TextFieldEx.setVerticalAlign is a native call in GFx. Keep
        // only fields on stage. The pinned player has no weak Dictionary.
        private static const centered:Dictionary = new Dictionary();

        private static function trackField(event:Event):void
        {
            if (event.type == Event.ADDED_TO_STAGE) centered[event.currentTarget] = true;
            else delete centered[event.currentTarget];
        }

        public static function alignText(field:TextField, align:String):void
        {
            if (!field) return;
            if (align == "center")
            {
                field.addEventListener(Event.ADDED_TO_STAGE,trackField);
                field.addEventListener(Event.REMOVED_FROM_STAGE,trackField);
                if (field.stage) centered[field] = true;
            }
            else
            {
                field.removeEventListener(Event.ADDED_TO_STAGE,trackField);
                field.removeEventListener(Event.REMOVED_FROM_STAGE,trackField);
                delete centered[field];
            }
        }

        // Supply geometry only. Moving a field, even just for the draw,
        // would mark its transform as script-owned on future frames.
        private static function textBoxes():Array
        {
            var boxes:Array = [];
            for (var key:Object in centered)
            {
                var field:TextField = key as TextField;
                if (!field.stage || !field.visible || field.alpha <= 0) continue;
                var parent:DisplayObject = field.parent;
                while (parent && parent.visible && parent.alpha > 0) parent = parent.parent;
                if (parent) continue;
                var m:Matrix = field.transform.concatenatedMatrix;
                if (!m || m.b || m.c || m.a <= 0 || m.d <= 0) continue;
                var r:Rectangle = field.getRect(field.stage);
                var height:Number = field.textHeight;
                if (!height && field.type == "input" && field.numLines)
                    height = field.getLineMetrics(0).height;
                if (height > 0) boxes.push([r.x,r.y,r.width,r.height,m.a,m.d,height]);
            }
            return boxes;
        }

        // The AVM moves a TextField on a wheel or scrollV write but
        // omits its scroll notification. CLIK listens on the field,
        // the scrollbar follows it, and its parent observes the result.
        // Track the actual line, never the wheel delta or button state.
        public static function watchScroll(area:Object):void
        {
            var line:int = area.textField ? area.textField.scrollV : 1;
            area.addEventListener(Event.EXIT_FRAME, function(event:Event):void
            {
                var control:Object = event.currentTarget;
                var field:TextField = control.textField;
                if (!control.stage || !field || !field.length || field.scrollV == line) return;
                line = field.scrollV;
                field.dispatchEvent(new Event(Event.SCROLL, true));
            });
        }

        // Keep the row objects and their reconnect lists intact. Rust
        // only needs the sides to reproduce the original order of ties.
        public static function orderPlayers(players:Array):void
        {
            var teams:Array = [];
            for each (var player:Object in players) teams.push(player.team);
            var order:Array = ExternalInterface.call("skhidRosterOrder", teams) as Array;
            if (order == null || order.length != players.length)
            {
                players.sortOn("team");
                return;
            }
            var rows:Array = players.slice();
            for (var i:int = 0; i < order.length; ++i) players[i] = rows[order[i]];
        }

        // The game listens for CLICK with a MouseEventEx.buttonIdx on
        // paper-doll slots, friends, rooms and many other controls.
        // Flash uses a different event name for each button. Preserve
        // hit testing and release-outside by translating only events
        // which the AVM actually dispatched to a display object.
        private static var mouseClass:Class;
        // A second quick click arrives as doubleClick, of the left
        // button: the shop's filters take it as a MouseEventEx too.
        private static const mouseKinds:Array = [
            "mouseDown", "mouseUp", "click",
            "rightMouseDown", "rightMouseUp", "rightClick",
            "middleMouseDown", "middleMouseUp", "middleClick",
            "doubleClick"
        ];

        private static function buttonEvent(event:MouseEvent):void
        {
            if (event is mouseClass) return;
            var target:DisplayObject = event.target as DisplayObject;
            var index:int = mouseKinds.indexOf(event.type);
            if (target == null || index < 0) return;
            var twice:Boolean = event.type == "doubleClick";
            var forwarded:MouseEvent = new mouseClass(twice ? event.type : mouseKinds[index % 3]);
            Object(forwarded).buttonIdx = twice ? 0 : uint(index / 3);
            forwarded.localX = event.localX;
            forwarded.localY = event.localY;
            forwarded.relatedObject = event.relatedObject;
            forwarded.ctrlKey = event.ctrlKey;
            forwarded.altKey = event.altKey;
            forwarded.shiftKey = event.shiftKey;
            forwarded.buttonDown = event.buttonDown;
            forwarded.delta = event.delta;
            event.stopImmediatePropagation();
            target.dispatchEvent(forwarded);
            if (index % 3 == 2 && !twice) followLink(target as TextField,event);
        }

        // GFx sends a link's event after the click of either button on
        // its text. The lobby chat notes the button at the click, then
        // opens a name's menu (right) or starts a reply (left) at the
        // link. The player sends it at the left press alone: no menu
        // ever, and a reply or menu by the button of the click before.
        private static var linking:Boolean;
        private static function ownLink(event:TextEvent):void
        {
            if (!linking) event.stopImmediatePropagation();
        }
        private static function followLink(field:TextField, click:MouseEvent):void
        {
            if (!field || !field.stage) return;
            var at:int = field.getCharIndexAtPoint(click.localX,click.localY);
            if (at < 0) return;
            var url:String = field.getTextFormat(at,at + 1).url;
            if (!url || url.indexOf("event:") != 0) return;
            linking = true;
            try
            {
                field.dispatchEvent(new TextEvent(TextEvent.LINK,true,false,url.substr(6)));
            }
            finally
            {
                linking = false;
            }
        }

        // The game attaches three callbacks with GFx::CreateFunction.
        // In a preview the original game remains the sole sender. Keep
        // the movie's function types and local feedback without issuing
        // chat messages, inventory moves or setting changes twice.
        private static function previewSetting(value:*):* { return value; }
        private static function setting(index:uint):Function
        {
            return function(value:*):*
            {
                return ExternalInterface.call("skhidSetting",index,value);
            };
        }
        private static function previewChat(text:*, channel:*):Boolean { return false; }
        private static function previewMove(moves:Array):Boolean { return false; }

        private static function moveItems(moves:Array):Boolean
        {
            return Boolean(ExternalInterface.call("skhidMove",moves));
        }

        private static function chatSender(document:Object):Function
        {
            return function(input:*, channel:int):Boolean
            {
                // The native private sender asks the calling movie for
                // this tab while the movie is still waiting for its reply.
                if (channel == 4)
                    return Boolean(ExternalInterface.call("skhidChat",
                        String(input.text),channel,document.active_tab_id()));
                return Boolean(ExternalInterface.call("skhidChat",String(input.text),channel));
            };
        }

        // The native API permits both named and numbered array members.
        // ExternalInterface drops the former. Restore the explicit pairs
        // only for calls which use this encoding, including nested rows.
        private static function restore(value:*):*
        {
            var key:String;
            if (value is Array)
            {
                var items:Array = value[0];
                for (var i:int = 0; i < items.length; ++i) items[i] = restore(items[i]);
                for (key in value[1]) items[key] = restore(value[1][key]);
                return items;
            }
            if (value != null && typeof value == "object")
            {
                for (key in value) value[key] = restore(value[key]);
            }
            return value;
        }

        // RoomsLook puts its controls directly on the content sprite,
        // above the backdrop. Report the input's bounds only.
        private static function roomControls(box:Object, domain:ApplicationDomain, add:Function):void
        {
            if (!("numChildren" in box)) return;
            var labels:Object = {
                st_srp_rooms_new:"RoomNew", st_srp_rooms_back:"RoomBack",
                st_srp_rooms_all:"RoomAll", st_srp_rooms_nothing:"RoomClear",
                st_srp_rooms_create:"RoomCreate", st_srp_rooms_join:"RoomJoin",
                st_srp_rooms_leave:"RoomLeave", st_srp_rooms_start_match:"RoomStart",
                st_srp_rooms_join_match:"RoomJoinMatch"
            };
            var words:Object = domain.getDefinition("survarium.data.LocalizationData");
            for (var i:int = 0; i < box.numChildren; ++i)
            {
                var button:Object = box.getChildAt(i);
                if (button is TextField)
                {
                    if (button.type == "input") add("RoomInput",button);
                    continue;
                }
                if (!("label" in button) || !("enabled" in button) || !button.enabled) continue;
                for (var key:String in labels)
                    if (button.label === words.getName(key)) add(labels[key],button);
            }
        }

        // Local interaction tests only. Read the centres of known visible
        // controls so the test can send ordinary mouse events at any
        // resolution. No display tree, labels or item data leave the AVM.
        private static function controls(document:Object):Array
        {
            var points:Array = [];
            var add:Function = function(slot:String, display:DisplayObject):Boolean
            {
                if (!display || !display.stage) return false;
                for (var item:DisplayObject = display; item != document.stage; item = item.parent)
                {
                    if (!item || !item.visible || item.alpha <= 0) return false;
                }
                var r:Rectangle = display.getBounds(document.stage);
                var x:int = Math.round(r.x + r.width / 2);
                var y:int = Math.round(r.y + r.height / 2);
                if (r.isEmpty() || x < 0 || y < 0 ||
                    x >= document.stage.stageWidth || y >= document.stage.stageHeight) return false;
                points.push([slot,x,y,r.contains(document.stage.mouseX,document.stage.mouseY)]);
                return true;
            };
            var bar:Object;
            var i:int;
            var domain:ApplicationDomain = ApplicationDomain.currentDomain;
            var tabs:Function = function(page:Object, names:Array, selected:String):void
            {
                if (!page || !page.dataProvider) return;
                for (var n:int = 0; n < names.length && n < page.dataProvider.length; ++n)
                {
                    var tab:Object = page.getButtonAt(n);
                    if (!tab) continue;
                    if (tab.enabled) add(names[n],tab);
                    if (page.selectedIndex == n) add(selected,tab);
                }
            };
            if ("show_artefact_offer" in document)
            {
                var context:Object = document.contextInfo;
                if (context && context.visible && context.contextText && context.contextText.length &&
                    context.contextText.text === domain.getDefinition("survarium.data.LocalizationData")
                        .format("st_srp_desk_change",""))
                    add("DeskPrompt",context);
                var board:Object = document.player_list;
                if (add("Scoreboard",board))
                {
                    add("AllyRow",board.players.team1list.getRendererAt(0));
                    add("EnemyRow",board.players.team2list.getRendererAt(0));
                    var rowMenu:Class = domain.getDefinition("survarium.controls.PlayerRowMenu") as Class;
                    for (i = 0; i < board.numChildren; ++i)
                    {
                        var popupMenu:Object = board.getChildAt(i);
                        if (!(popupMenu is rowMenu) || !popupMenu.visible) continue;
                        if (popupMenu.state == rowMenu.TOLD)
                        {
                            add("RowReply",popupMenu);
                            break;
                        }
                        if (popupMenu.state != rowMenu.OPEN) break;
                        var rowActions:Object = {
                            st_srp_hud_add_friend:"AddFriend", st_srp_hud_mute_hide:"MuteChat",
                            st_srp_hud_mute_mask:"MaskChat", st_srp_hud_unmute:"UnmuteChat",
                            st_srp_hud_voice_mute:"MuteVoice", st_srp_hud_voice_unmute:"UnmuteVoice"
                        };
                        var words:Object = domain.getDefinition("survarium.data.LocalizationData");
                        for (var j:int = 0; j < popupMenu.numChildren; ++j)
                        {
                            var option:Object = popupMenu.getChildAt(j);
                            if (!option.numChildren) continue;
                            var caption:TextField = option.getChildAt(0) as TextField;
                            for (var actionKey:String in rowActions)
                                if (caption && caption.text === words.getName(actionKey))
                                    add(rowActions[actionKey],option);
                        }
                        break;
                    }
                }
                // The timeline can leave the field visible until the
                // first chat close. Focus marks an active input.
                if (document.chat && document.chat.text_inpput && document.stage.focus &&
                    document.stage.focus === document.chat.text_inpput.textField)
                    add("ChatInput",document.chat.text_inpput);
                var profiles:Class = domain.getDefinition("HUDProfileSelector") as Class;
                for (i = 0; i < document.numChildren; ++i)
                {
                    var hudPanel:Object = document.getChildAt(i);
                    if (hudPanel is profiles)
                    {
                        if (add("KitSelector",hudPanel))
                            tabs(hudPanel.profileSelector.tabPage,["FirstKit","SecondKit","ThirdKit"],"SelectedKit");
                        break;
                    }
                }
                return points;
            }
            if ("playersBar" in document && "freeViewButton" in document)
            {
                bar = document.playersBar;
                // The second row in the test roster belongs to a player
                // with two connections. Never expose the row's data.
                if (bar && bar.dataProvider && bar.dataProvider.length >= 2)
                {
                    var playerButton:Object = bar.getButtonAt(1);
                    if (playerButton)
                    {
                        add("FirstPerson",playerButton.btnFirstView);
                        add("ThirdPerson",playerButton.btnThirdView);
                    }
                }
                add("FreeView",document.freeViewButton);
                // SvButtonCamera's icon extends beyond its hit rectangle,
                // the transparent shape in the first layer.
                var camera:Object = document.btn_camera;
                if (camera && camera.numChildren > 0) add("SmoothCamera",camera.getChildAt(0));
                add("PlayPause",document.btn_play);
                add("NextFrame",document.btn_next_frame);
                add("PreviousFrame",document.btn_previous_frame);
                return points;
            }
            if ("action_select" in document || "topMenu" in document || "sign_in_btn" in document)
            {
                var modal:Object = domain.getDefinition("scaleform.gfx.FocusManager").getModalClip();
                if (modal && "textFieldAction" in modal && add("BindPrompt",modal)) return points;
                if (modal && "btnAccept" in modal && "btnCancel" in modal)
                {
                    if ("sign_in_btn" in document && "scrollBar" in modal)
                    {
                        add("TermsText",modal.textField);
                        add(modal.btnAccept.enabled ? "Confirm" : "ReadToEnd",modal.btnAccept);
                    }
                    else add("Confirm",modal.btnAccept);
                    add("Cancel",modal.btnCancel);
                    return points;
                }
            }
            if ("sign_in_btn" in document)
            {
                add("SignIn", document.sign_in_btn);
                return points;
            }
            if ("action_select" in document)
            {
                var settings:Object = document.settings_window;
                if (settings && settings.visible)
                {
                    add("CloseSettings",settings.btn_close);
                    bar = settings.tabs;
                    if (bar && bar.dataProvider)
                        for (i = 0; i < 4 && i < bar.dataProvider.length; i++)
                            add(["GameplayTab","ControlsTab","VideoTab","AudioTab"][i],bar.getButtonAt(i));
                    var content:Object = settings.settings_content;
                    if (content && content.currentFrame == 1 && "_no_in_batle" in content &&
                        content._no_in_batle && content._no_in_batle.enabled)
                        add("HideChat",content._no_in_batle);
                    add("CancelSettings",settings.btn_cancel);
                    if (settings.btn_accept && settings.btn_accept.enabled)
                        add("ApplySettings",settings.btn_accept);
                    if (content && content.currentFrame == 1)
                    {
                        var language:Object = content.getChildByName("_srp_language");
                        if (language && language.enabled && add("Language",language) && language.selected)
                        {
                            // CLIK adds the popup on a stage canvas. Only
                            // inspect the list owned by this control.
                            var stage:Object = document.stage;
                            var canvas:Object = stage.getChildAt(stage.numChildren - 1);
                            if ("numChildren" in canvas && canvas.numChildren)
                            {
                                var popup:Object = canvas.getChildAt(canvas.numChildren - 1);
                                if ("focusTarget" in popup && popup.focusTarget === language &&
                                    "getRendererAt" in popup && popup.dataProvider)
                                    for (i = 0; i < 2 && i < popup.dataProvider.length; ++i)
                                        add(i == 0 ? "FirstLanguage" : "SecondLanguage",popup.getRendererAt(i));
                            }
                        }
                    }
                    if (content && content.currentFrame == 2)
                    {
                        var keys:Object = settings.getChildByName("_srp_keys_window");
                        if (keys && keys.visible)
                        {
                            var panel:Object = keys.getChildByName("_srp_keys_window_panel");
                            if (panel)
                            {
                                add("CloseBindings",panel.getChildByName("_srp_keys_window_close"));
                                var body:Object = panel.getChildByName("_srp_keys_window_body");
                                // The fixed action 4 is Jump. Never inspect
                                // a player's chosen key or pending input.
                                if (body) add("JumpBinding",body.getChildByName("_srp_keys_window_row_4"));
                            }
                        }
                        else add("Bindings",content.getChildByName("_srp_keys_button"));
                    }
                    if (content && content.currentFrame == 3 && "_fscr_resolution" in content)
                    {
                        var resolution:Object = content._fscr_resolution;
                        if (resolution && resolution.enabled)
                        {
                            if (resolution.prevBtn && resolution.prevBtn.enabled) add("PreviousResolution",resolution.prevBtn);
                            if (resolution.nextBtn && resolution.nextBtn.enabled) add("NextResolution",resolution.nextBtn);
                        }
                    }
                }
                bar = document.action_select.menu_buttons;
                if (bar && bar.dataProvider)
                {
                    for (i = 0; i < bar.dataProvider.length; i++)
                    {
                        switch (bar.dataProvider[i].action)
                        {
                            case "back": add("Back",bar.getButtonAt(i)); break;
                            case "settings": add("Options",bar.getButtonAt(i)); break;
                            case "exit_to_os": add("Quit",bar.getButtonAt(i)); break;
                            case "leave_match": add("Leave",bar.getButtonAt(i)); break;
                        }
                    }
                }
            }
            if ("topMenu" in document && document.topMenu)
            {
                if (document.victory_screen && add("CloseResults", document.victory_screen.btn_close))
                    return points;
                add("Settings",document.statusPanel.btn_settings);
                add("Power",document.statusPanel.btn_off);
                add("Inventory",document.topMenu.inventoryTab);
                add("Shop",document.topMenu.getRenderer(document.topMenu.SHOP_INDEX));
                var top:Object = document.topMenu;
                add("Character",top.skillsTab);
                add("Clan",top.getRenderer(top.CLAN_INDEX));
                add("Rooms",top.getRenderer(top.MAP_INDEX));
                add("Players",top.getRenderer(top.RANK_INDEX));
                // The seventh tab is selected by the faction button
                // in StatusPanel. It has no renderer in the top bar.
                add("Missions",top.questButton);
                if (document.profileSelector)
                    tabs(document.profileSelector.tabPage,["FirstKit","SecondKit","ThirdKit"],"SelectedKit");
                if (document.charWindow && document.charWindow.visible)
                    tabs(document.charWindow.skillsTabPage,
                        ["FirstSkill","SecondSkill","ThirdSkill","FourthSkill","FifthSkill"],"SelectedSkill");
                add("PlayersWindow",document.ranking);
                add("ClanWindow",document.clanWindow);
                add("MissionsWindow",document.questWindow);
                if (domain.hasDefinition("survarium.rooms.RoomsWindow"))
                {
                    var rooms:Object = domain.getDefinition("survarium.rooms.RoomsWindow").me;
                    // Measure the backdrop. getBounds on the whole
                    // window includes rows beyond the scroll mask.
                    if (rooms && rooms.shown && rooms.numChildren > 1 &&
                        add("RoomsWindow",rooms.getChildAt(0)))
                        roomControls(rooms.getChildAt(1),domain,add);
                }
                if (domain.hasDefinition("survarium.controls.SrvContextMenu"))
                {
                    var context:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
                    if (context.visisble) add("ContextMenu",context.getInstance());
                }
                if (document.bottom_panel)
                {
                    add("Friends",document.bottom_panel.btnFriends);
                    add("Notifications",document.bottom_panel.btnShowLogList);
                    var chats:Object = document.bottom_panel.tabsBar;
                    if (chats && chats.dataProvider && chats.dataProvider.length > 0)
                        add("ChatTab",chats.getButtonAt(0));
                }
                // A tab is a sibling of the chat. Describe only the
                // first visible history and whether it follows new lines.
                if (document.chat && document.chat.parent)
                {
                    var tabsParent:Object = document.chat.parent;
                    for (i = tabsParent.numChildren - 1; i >= 0; --i)
                    {
                        var window:Object = tabsParent.getChildAt(i);
                        if (!("text_chat" in window) || !window.visible) continue;
                        if (window.text_inpput) add("ChatField",window.text_inpput.textField);
                        var history:Object = window.text_chat;
                        // The first name link of the lines in view.
                        var lines:TextField = history ? history.textField : null;
                        if (lines && lines.length)
                        {
                            var from:int = lines.getLineOffset(lines.scrollV - 1);
                            for (var c:int = from; c < lines.length && c < from + 400; ++c)
                            {
                                var glyph:Rectangle = lines.getTextFormat(c,c + 1).url ? lines.getCharBoundaries(c) : null;
                                if (!glyph) continue;
                                var name:Point = lines.localToGlobal(new Point(glyph.x + glyph.width / 2,glyph.y + glyph.height / 2));
                                points.push(["ChatName",Math.round(name.x),Math.round(name.y),false]);
                                break;
                            }
                        }
                        if (history && history.textField && history.textField.maxScrollV > 1 &&
                            history.position == history.textField.scrollV &&
                            add(history.position == history.textField.maxScrollV ?
                                "ChatLatest" : "ChatHistory",history.textField)) break;
                    }
                }
                var panel:Object = document.statusPanel;
                add("MatchSettings",panel.dropDownButton);
                var match:Object = panel.matchSettings;
                var bots:Object = match ? match.getChildByName("pvbGame") : null;
                if (bots && bots.checkBoxTrainingBattle && bots.checkBoxTrainingBattle.enabled)
                {
                    if (bots.checkBoxTrainingBattle.selected && panel.playBtn.enabled)
                        add("PlayBots",panel.playBtn);
                    add("VersusBots",bots.checkBoxTrainingBattle);
                }
                var inventory:Object = document.inventory_list;
                var desk:Object = domain.hasDefinition("survarium.range.DeskMode") ?
                    domain.getDefinition("survarium.range.DeskMode") : null;
                if (inventory && inventory.visible && inventory.itemsTileList)
                {
                    if (desk && desk.listing) add("DeskList",inventory);
                    var drag:Object = domain.getDefinition("scaleform.clik.managers.DragManager");
                    if (drag.inDrag()) add("DragIcon",drag.getDragCanvas());
                    var entry:Object = domain.getDefinition("survarium.range.RangeEntry");
                    var slots:Object = domain.getDefinition("survarium.constants.ProfileSlot");
                    var paper:Object = document.player_profile.paperDoll;
                    for each (var index:int in [slots.WEAPON_1, slots.WEAPON_2])
                    {
                        var held:Object = paper.getSlotAt(index);
                        if (held && entry.offered(held.data) && add("Equipped",held as DisplayObject)) break;
                    }
                    var list:Object = inventory.itemsTileList;
                    for (i = 0; i < 128; i++)
                    {
                        var renderer:Object = list.getRendererAt(i);
                        if (!renderer) continue;
                        if (entry.offered(renderer.data) && add("Weapon",renderer as DisplayObject)) break;
                    }
                }
                var menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu").getInstance();
                if (menu && menu.stage && menu.contextList)
                {
                    bar = menu.contextList.list;
                    var languageData:Object = domain.getDefinition("survarium.data.LocalizationData");
                    if (bar && bar.dataProvider)
                    {
                        var entries:Object = {st_srp_range_go:"RangeEntry",scope_window_title:"AttachmentsEntry",
                            btn_upgrade_label:"AppearanceEntry",btn_reroll_label:"ModificationsEntry",craft:"CraftEntry"};
                        for (var key:String in entries)
                        {
                            var label:String = languageData.getName(key);
                            if (!label) continue;
                            for (i = 0; i < bar.dataProvider.length; ++i)
                                if (bar.dataProvider[i].name === label) add(entries[key],bar.getButtonAt(i));
                        }
                    }
                }
                var workshop:Object = document.modifierWindow;
                if (workshop && workshop.visible && workshop.stage)
                {
                    add("WorkshopCancel",workshop.btnCancel);
                    var container:Object = workshop.container;
                    var arrow:Class = domain.getDefinition("survarium.upgrade.PageArrow") as Class;
                    if (container && arrow)
                        for (i = 0; i < container.numChildren; ++i)
                        {
                            var child:Object = container.getChildAt(i);
                            if (child is arrow && child.enabled && add("PageArrow",child)) break;
                        }
                    var parts:Array = [workshop.camoSlot,workshop.secondSightSlot,workshop.muzzleSlot,
                        workshop.gripSlot].concat(workshop.partSlots);
                    for each (var part:Object in parts)
                        if (add("AttachmentSlot",part)) break;
                    if (!add("AppearanceSlot",workshop.decalSlot))
                        add("AppearanceSlot",workshop.decalSlot2);
                    var sandbox:Object = workshop.sandboxPanel;
                    if (sandbox && sandbox.visible)
                    {
                        if (sandbox.goButton.enabled) add(desk && desk.fitting ? "DeskTake" : "RangeGo",sandbox.goButton);
                        if (sandbox.resetButton.enabled) add("RangeReset",sandbox.resetButton);
                        if (sandbox.picker.nextRound.enabled) add("NextRound",sandbox.picker.nextRound);
                        if (sandbox.picker.prevRound.enabled) add("PreviousRound",sandbox.picker.prevRound);
                    }
                }
            }
            return points;
        }

        // A tab switch can focus the new field during RENDER. CLIK
        // responds by focusing its parent TextInput and invalidating
        // the control again. Finish that layout before accepting a key
        // or asking whether the player is typing.
        private static function finishInput(document:Object):void
        {
            var focus:Object = document.stage.focus;
            var control:Object = focus is TextField ? focus.parent : focus;
            if (!control || !("textField" in control) || !("validateNow" in control)) return;
            var field:TextField = control.textField as TextField;
            if (!field || field.parent != control || field.type != "input") return;
            if (focus !== control && focus !== field) return;
            // A new tab can give the child focus before TextInput has
            // installed its FOCUS_IN listener. Notify the same manager
            // as that listener, so validation removes the hint before
            // the first edit and tracks the right control on focus out.
            if (focus === field && "focused" in control && !control.focused && control.focusable)
            {
                var handler:Object = ApplicationDomain.currentDomain.getDefinition(
                    "scaleform.clik.managers.FocusHandler");
                handler.getInstance().setFocus(control);
            }
            control.validateNow();
            // Reopening chat in the same frame can reuse the focused
            // state. There is then no state animation to hand focus
            // down. Respect any different target chosen by validation.
            if (document.stage.focus === control && field.stage === document.stage &&
                control.visible && field.visible && field.type == "input")
                document.stage.focus = field;
        }

        // The host tests a resting pointer again with two moves of its
        // own (Stage::test_pointer). No listener of the movie hears them.
        private static var probing:Boolean;
        private static function probeMove(event:MouseEvent):void
        {
            if (probing) event.stopImmediatePropagation();
        }

        // The game sends each Shift, Ctrl and Alt under its own Windows
        // code, 160 to 165, and the movies test for those (KeyCode.as).
        // The player knows only 16, 17 and 18 and which side was pressed.
        private static function sideKey(event:KeyboardEvent):void
        {
            var side:uint = event.keyLocation;
            if ((side == 1 || side == 2) && event.keyCode >= 16 && event.keyCode <= 18)
                event.keyCode = 160 + (event.keyCode - 16) * 2 + side - 1;
        }

        // GFx's sort (its template at 0x72B4A0 of the game): a stable
        // insertion up to nine rows, and above that the median of three
        // with both scans stopping on equal rows. Rows that compare
        // equal keep the places the game gave them, where the player's
        // own sort moves two of them at every call.
        private static function order(rows:Array, first:int, end:int, less:Function):void
        {
            var i:int;
            var j:int;
            var row:*;
            while (end - first > 9)
            {
                var middle:int = first + (end - first) / 2;
                row = rows[first]; rows[first] = rows[middle]; rows[middle] = row;
                i = first + 1;
                j = end - 1;
                if (less(rows[j],rows[i])) { row = rows[j]; rows[j] = rows[i]; rows[i] = row; }
                if (less(rows[first],rows[i])) { row = rows[first]; rows[first] = rows[i]; rows[i] = row; }
                if (less(rows[j],rows[first])) { row = rows[j]; rows[j] = rows[first]; rows[first] = row; }
                for (;;)
                {
                    do ++i; while (less(rows[i],rows[first]));
                    do --j; while (less(rows[first],rows[j]));
                    if (i > j) break;
                    row = rows[i]; rows[i] = rows[j]; rows[j] = row;
                }
                row = rows[first]; rows[first] = rows[j]; rows[j] = row;
                order(rows,first,j,less);
                first = i;
            }
            for (j = first + 1; j < end; ++j)
            {
                for (i = j; i > first && less(rows[i],rows[i - 1]); --i)
                {
                    row = rows[i]; rows[i] = rows[i - 1]; rows[i - 1] = row;
                }
            }
        }

        // The movies' calls of sort and sortOn arrive here (movie/compat.rs).
        // Other receivers and the options no movie uses keep the player's.
        private static function sort(list:*, rest:Array):*
        {
            var compare:Function = rest.length ? rest[0] as Function : null;
            if (!(list is Array) || compare == null || (rest.length > 1 && rest[1]))
                return list.sort.apply(list,rest);
            order(list as Array,0,list.length,function(a:*, b:*):Boolean { return compare(a,b) < 0; });
            return list;
        }

        private static function sortOn(list:*, names:*, options:*):*
        {
            var fields:Array = names is Array ? names : [names];
            var flags:Array = [];
            for (var f:int = 0; f < fields.length; ++f)
            {
                flags[f] = options is Array ? uint(options[f]) : uint(options);
                // Case-insensitive 1, descending 2, numeric 16.
                if (!(list is Array) || (flags[f] & ~19)) return list.sortOn(names,options);
            }
            order(list as Array,0,list.length,function(a:Object, b:Object):Boolean
            {
                for (var k:int = 0; k < fields.length; ++k)
                {
                    var x:* = a[fields[k]];
                    var y:* = b[fields[k]];
                    if (flags[k] & 16)
                    {
                        x = Number(x);
                        y = Number(y);
                    }
                    else
                    {
                        x = String(x);
                        y = String(y);
                        if (flags[k] & 1)
                        {
                            x = x.toLowerCase();
                            y = y.toLowerCase();
                        }
                    }
                    if (x < y) return !(flags[k] & 2);
                    if (x > y) return Boolean(flags[k] & 2);
                }
                return false;
            });
            return list;
        }

        // GFx tests a point in stage coordinates. The player reads it in
        // the document's, which the movie scales to the window. The movie's
        // calls of hitTestPoint arrive here (movie/compat.rs), by the same
        // receiver and arguments.
        private static function stageHitTest(document:DisplayObject):Function
        {
            return function(x:Number, y:Number, shape:Boolean = false):Boolean
            {
                var point:Point = this.root === document ? document.globalToLocal(new Point(x,y)) : new Point(x,y);
                return this.hitTestPoint(point.x,point.y,shape);
            };
        }

        public static function attach(document:Object):void
        {
            // On prototypes, as the calls keep their receivers. Out of
            // every for..in, which follows a prototype's own names.
            DisplayObject.prototype.skhidHitTestPoint = stageHitTest(document as DisplayObject);
            DisplayObject.prototype.setPropertyIsEnumerable("skhidHitTestPoint",false);
            Object.prototype.skhidSort = function(...rest):* { return sort(this,rest); };
            Object.prototype.setPropertyIsEnumerable("skhidSort",false);
            Object.prototype.skhidSortOn = function(names:*, options:* = 0):* { return sortOn(this,names,options); };
            Object.prototype.setPropertyIsEnumerable("skhidSortOn",false);
            ExternalInterface.addCallback("skhid", function(op:String, path:String, args:Array, packed:Boolean):Array
            {
                var parts:Array = path.split(".");
                var receiver:Object = document;
                var member:String = parts.pop();
                try
                {
                    if (packed)
                    {
                        for (var i:int = 0; i < args.length; ++i) args[i] = restore(args[i]);
                    }
                    for each (var part:String in parts)
                    {
                        receiver = receiver[part];
                    }
                    // A one-element result distinguishes a void method, a null
                    // return and a failed lookup. Never echo call arguments.
                    switch (op)
                    {
                        case "focus": finishInput(document); return [undefined];
                        case "probe": probing = args[0]; return [undefined];
                        case "controls": return [controls(document)];
                        case "textBoxes": return [textBoxes()];
                        case "enabled":
                            var button:Object = receiver[member];
                            return [button == null ? null : button.enabled];
                        case "canPaste":
                        case "canCopy":
                            var field:TextField = document.stage.focus as TextField;
                            if (!field || field.stage !== document.stage) return [false];
                            return [op == "canPaste" ? field.type == "input" :
                                !field.displayAsPassword && field.selectionBeginIndex != field.selectionEndIndex];
                        case "mount":
                            var domain:ApplicationDomain = ApplicationDomain.currentDomain;
                            if (domain.hasDefinition("scaleform.gfx.MouseEventEx"))
                            {
                                mouseClass = domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
                                for each (var eventName:String in mouseKinds)
                                    document.stage.addEventListener(eventName,buttonEvent,true,int.MAX_VALUE);
                            }
                            if (domain.hasDefinition("scaleform.gfx.FocusManager"))
                            {
                                domain.getDefinition("scaleform.gfx.FocusManager").host = document.stage;
                            }
                            if (domain.hasDefinition("scaleform.gfx.Extensions"))
                            {
                                var extension:Object = domain.getDefinition("scaleform.gfx.Extensions");
                                if ("host" in extension) extension.host = document.stage;
                            }
                            for each (var keyEvent:String in [KeyboardEvent.KEY_DOWN,KeyboardEvent.KEY_UP])
                            {
                                document.stage.addEventListener(keyEvent,sideKey,true,int.MAX_VALUE);
                                document.stage.addEventListener(keyEvent,sideKey,false,int.MAX_VALUE);
                            }
                            document.stage.addEventListener(TextEvent.LINK,ownLink,true,int.MAX_VALUE);
                            // After Extensions, which follows these moves too.
                            document.stage.addEventListener(MouseEvent.MOUSE_MOVE,probeMove,true,int.MAX_VALUE);
                            document.stage.addEventListener(MouseEvent.MOUSE_MOVE,probeMove,false,int.MAX_VALUE);
                            // CLIK installs the bottom bar's RESIZE handler in
                            // configUI. It must see the initial viewport, or
                            // Rooms opens above the stage. Validate only the
                            // bar here. An extra global RENDER starts the
                            // trader selection before inventory data arrives.
                            if ("bottom_panel" in document && document.bottom_panel)
                                document.bottom_panel.validateNow();
                            document.stage.dispatchEvent(new Event(Event.RESIZE));
                            return [undefined];
                        case "invoke":
                            // The native caller tries these methods without
                            // asking for a result. In 111 even the lobby
                            // which receives set_fps omits it, and no movie
                            // takes the recent chat lines.
                            if ((path == "set_fps" || path == "set_viewport" || path == "add_chat_recent") &&
                                !(member in receiver)) return [undefined];
                            if (path == "set_settings" && args[1] is Array)
                            {
                                for each (var row:Object in args[1])
                                {
                                    if (row && row.setter === true) row.setter = previewSetting;
                                    else if (row && row.setter is Number) row.setter = setting(row.setter);
                                }
                            }
                            return [receiver[member].apply(receiver, args)];
                        case "connect":
                            if (path == "chat.send_function") receiver[member] = chatSender(document);
                            else if (path == "player_profile._relocateFunction") receiver[member] = moveItems;
                            else return [];
                            return [undefined];
                        case "bind":
                            if (path == "chat.send_function") receiver[member] = previewChat;
                            else if (path == "player_profile._relocateFunction") receiver[member] = previewMove;
                            else return [];
                            return [undefined];
                        case "enable":
                        case "highlight":
                            var indexed:Boolean = !(args[0] is Boolean);
                            var target:* = indexed ? receiver[member].call(receiver,args[0]) : receiver[member];
                            var enabled:Boolean = indexed || Boolean(args[0]);
                            if (op == "enable") document.enable_element(target,enabled);
                            else document.highlight_element(target,enabled);
                            return [undefined];
                        case "get":
                            return [receiver[member]];
                        case "set":
                            receiver[member] = args[0];
                            return [undefined];
                    }
                }
                catch (error:Error)
                {
                    // The first line can include a game-supplied value.
                    // Only identify code locations after the AVM's frame
                    // separator. Keep the error message inside the movie.
                    var stack:String = error.getStackTrace();
                    var frames:Array = [];
                    if (stack)
                    {
                        for each (var frame:String in stack.split("\n\tat ").slice(1,13))
                        {
                            var method:String = frame.split("/").pop().split("(")[0];
                            var stamp:uint = 0;
                            for (var c:int = 0; c < method.length; ++c)
                                stamp = stamp * 31 + method.charCodeAt(c);
                            frames.push(stamp);
                        }
                    }
                    return [false, error.errorID, frames];
                }
                return [];
            });
        }
    }
}
