package
{
    import flash.display.BitmapData;
    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.utils.Dictionary;
    import flash.utils.getQualifiedClassName;
    import flash.utils.setTimeout;
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.events.UncaughtErrorEvent;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;
    import flash.net.URLRequest;
    import flash.system.ApplicationDomain;
    import flash.system.LoaderContext;
    import flash.text.Font;
    import flash.text.TextField;
    import flash.text.TextFormat;

    // The Settings' gameplay tab with its "HUD:" group (exe patch 83,
    // docs/notes/hide-hit-markers-scores.md) in the rebuilt main menu: the
    // exe's answers (root.srp_check_option, root.srp_hud_texts), the tab's two
    // columns (Friends and Language; HUD: the crosshair list, the hit marker list,
    // Hide player scores, Hide quests, Static minimap, the minimap position
    // list), their edges, spacing and fit in every dictionary; Hide quests as
    // the stock quest progress inverted; the crosshair list's Dynamic and
    // Static as the stock static crosshair, Hidden as patch 83's; each pending
    // until Apply, Cancel dropping it; the other tabs; the glyphs. Ends on the
    // gameplay tab, then with Hide player scores checked (Apply enabled), then
    // the crosshair list open, then the minimap position list open, for
    // check.sh's screenshots. Prints "SETTINGS ..." lines and "SETTINGS RESULT
    // pass" or "SETTINGS RESULT fail: ...". No game or server.
    public class SettingsHarness extends Sprite
    {
        private static const NAMES:Array = ["srp_hide_scores", "srp_map_names", "srp_minimap_names"];
        // Each name's label in a row of check.sh's texts.
        private static const LABELS:Array = [1, 13, 50];
        // The hit marker list's three choices in a row of check.sh's texts.
        private static const HIT_CHOICES:Array = [0, 35, 36];
        // "Start oxygen tank on respawn" (patch 252): its setting and its label's row of check.sh's texts.
        private static const TANK:String = "srp_tank_autostart";
        private static const TANK_LABEL:int = 49;
        // "Performance readout" (patch 285), the Graphics tab's: its setting and its label's row of check.sh's texts.
        private static const PERF:String = "srp_perf_readout";
        private static const PERF_LABEL:int = 60;

        private static const STOCK_LABELS:Array = ["Invitations from friends only", "Notify when friends are online",
            "Enable message censorship", "Accept private messages from friends only", "Hide chat in match", "Hide spam",
            "", "Static crosshair", "Fix minimap", "", "Show quest progress in match", "Transparency"];

        private var loader:Loader = new Loader();
        private var frames:int = 0;
        // The texts of check.sh (texts[n][14..16]: "Renderer", "DirectX 11", "Vulkan/DXVK").
        private var texts:Array;
        // The gameplay tab's settings and values as check() gave them.
        private var gameplay:Array;

        public function SettingsHarness()
        {
            loader.contentLoaderInfo.addEventListener(Event.INIT, loaded);
            loader.contentLoaderInfo.addEventListener("ioError", function(e:Event):void {
                trace("SETTINGS RESULT fail: " + e);
            });
            // The menu calls the exe (ExternalInterface), which a test player lacks.
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
                function(e:UncaughtErrorEvent):void { e.preventDefault(); });
            addChild(loader);
            loader.load(new URLRequest("main_menu.swf"), new LoaderContext(false, new ApplicationDomain()));
        }

        private function loaded(e:Event):void
        {
            addEventListener(Event.ENTER_FRAME, tick);
        }

        private function require(value:Boolean, message:String):void
        {
            if (!value) throw new Error(message);
        }

        // A click of Apply or Cancel. Outside the game the exe calls after it
        // may throw; what the buttons did before them is what is checked.
        private function click(button:*):void
        {
            var buttonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
            try
            {
                button.dispatchEvent(new buttonEvent("buttonClick"));
            }
            catch (error:Error)
            {
            }
        }

        private function tick(e:Event):void
        {
            if (++frames < 10) return;
            removeEventListener(Event.ENTER_FRAME, tick);
            try
            {
                check();
                if (loaderInfo.parameters.displayHints) return;
                trace("SETTINGS RESULT pass");
            }
            catch (error:Error)
            {
                if (loaderInfo.parameters.displayHints)
                {
                    trace("DISPLAY HINTS fail: " + error.getStackTrace());
                    return;
                }
                trace("SETTINGS RESULT fail: " + error.message);
            }
            frames = 0;
            var settings:* = Object(loader.content).settings_window;
            addEventListener(Event.ENTER_FRAME, function(e:Event):void {
                ++frames;
                // the Graphics tab's screenshots with the checkboxes' labels as the game draws them (after the
                // checks of the layout, which measure the fields where Ruffle has them)
                if (frames > 255 && frames < 540) centreCheckboxTexts(stage, true);
                if (frames == 540) centreCheckboxTexts(stage, false);
                if (frames == 20)
                {
                    if (settings.btn_accept.enabled) trace("SETTINGS RESULT fail: Apply enabled before the screenshot");
                    trace("SETTINGS SHOT settings");
                }
                // the weapon view's window open (patch 219)
                if (frames == 40)
                {
                    click(settings.settings_content.getChildByName("_srp_weapon_view"));
                    trace("SETTINGS weapon view shot: " + settings.getChildByName("_srp_weapon_view_window").visible);
                }
                if (frames == 45) trace("SETTINGS SHOT weapon-view");
                // the movie scaled 2 (MainMenu's UI scale; the window fitted to the screen: the preview about
                // its size at 2560x1440), the red dot's view: the pictures drawn at the screen's pixels
                if (frames == 50)
                {
                    var wv:* = settings.getChildByName("_srp_weapon_view_window");
                    wv.close();
                    root.scaleX = root.scaleY = 2;
                    click(settings.settings_content.getChildByName("_srp_weapon_view"));
                    wv.tabs[2].dispatchEvent(new (loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class)("buttonClick"));
                    var pane:* = wv.preview.frame.getBounds(stage);
                    trace("SETTINGS weapon view at 2: the preview " + Math.round(pane.width) + "x" + Math.round(pane.height) + " on the screen");
                }
                if (frames == 55) trace("SETTINGS SHOT weapon-view-2x");
                if (frames == 76)
                {
                    settings.getChildByName("_srp_weapon_view_window").close();
                    root.scaleX = root.scaleY = 1;
                    click(settings.settings_content.getChildByName("_srp_weapon_view"));
                }
                if (frames == 78) settings.getChildByName("_srp_weapon_view_window").close();
                if (frames == 80)
                {
                    settings.settings_content.getChildByName("_srp_hide_scores").selected = true;
                    if (!settings.btn_accept.enabled) trace("SETTINGS RESULT fail: the toggle did not enable Apply");
                }
                if (frames == 100) trace("SETTINGS SHOT checked");
                if (frames == 110) settings.settings_content.getChildByName("_srp_crosshair").open();
                if (frames == 130) trace("SETTINGS SHOT open");
                if (frames == 150)
                {
                    settings.settings_content.getChildByName("_srp_crosshair").close();
                    settings.settings_content.getChildByName("_srp_hit_markers").open();
                }
                if (frames == 160) trace("SETTINGS SHOT hits");
                if (frames == 200)
                {
                    settings.settings_content.getChildByName("_srp_hit_markers").close();
                    settings.settings_content._setter_static_minimap_position.open();
                }
                if (frames == 230) trace("SETTINGS SHOT minimap");
                if (frames == 240)
                {
                    settings.settings_content._setter_static_minimap_position.close();
                    // the toggle of the checked shot dropped
                    click(settings.btn_cancel);
                }
                // the Graphics tab after the gameplay shots: its controls tell their changes a frame later
                if (frames == 250)
                {
                    try
                    {
                        checkGraphics(settings, settings.settings_content, gameplay[0], gameplay[1]);
                    }
                    catch (error:Error)
                    {
                        trace("SETTINGS RESULT fail: " + error.message);
                    }
                }
                if (frames == 270) graphicsTab(settings, "1");
                if (frames == 300) trace("SETTINGS SHOT graphics");
                if (frames == 301) checkPerfReadout(settings, settings.settings_content);
                // the Vulkan options' panel open (Vulkan picked), for its screenshot
                if (frames == 350) click(settings.settings_content.getChildByName("_srp_vulkan"));
                if (frames == 365) trace("SETTINGS SHOT vulkan");
                // the panel's controls are the column's: each in the look of the same control outside it
                if (frames == 366)
                {
                    try
                    {
                        checkVulkanLook(settings);
                    }
                    catch (error:Error)
                    {
                        trace("SETTINGS RESULT fail: " + error.message);
                    }
                }
                // one option's hint shown (the game's tooltip, CLIK's 300 ms after the pointer comes over it), under
                // its option; its x moved to a pointer on the checkbox (a test player's pointer is not there)
                if (frames == 380)
                {
                    var hinted:* = vulkanControl(settings, "_srp_dxvk_low_latency");
                    hinted.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER, true));
                }
                if (frames == 410)
                {
                    var tip:DisplayObject = named(stage, "_tip") || tipOf(stage);
                    var at:Rectangle = vulkanControl(settings, "_srp_dxvk_low_latency").getBounds(stage);
                    if (tip == null) trace("SETTINGS RESULT fail: Vulkan options: no hint shown over an option");
                    else
                    {
                        // over the panel, not under it (the popups' canvas comes back on top of what the stage gets)
                        var canvas:DisplayObject = named(stage, "_srp_vulkan_panel").parent;
                        if (stage.getChildIndex(tip) < stage.getChildIndex(canvas))
                            trace("SETTINGS RESULT fail: Vulkan options: the hint is drawn under the panel");
                        // under the option, not over it
                        var placed:Rectangle = tip.getBounds(stage);
                        if (placed.top < at.bottom)
                            trace("SETTINGS RESULT fail: Vulkan options: the hint covers its option (" + placed + ", " + at + ")");
                        // the same padding on its four sides (the text's box: a TextField's 2 px gutter inside it)
                        var tc:* = tip;
                        var box:DisplayObject = tc.getChildAt(0);
                        var fields:Array = [];
                        for (var fi:int = 0; fi < tc.numChildren; ++fi)
                            if (tc.getChildAt(fi) is TextField && tc.getChildAt(fi).visible) fields.push(tc.getChildAt(fi));
                        var textLeft:Number = 1e9, textTop:Number = 1e9, textRight:Number = 0, textBottom:Number = 0;
                        for each (var tf:TextField in fields)
                        {
                            textLeft = Math.min(textLeft, tf.x + 2);
                            textTop = Math.min(textTop, tf.y + 2);
                            textRight = Math.max(textRight, tf.x + 2 + tf.textWidth);
                            textBottom = Math.max(textBottom, tf.y + 2 + tf.textHeight);
                        }
                        var pads:Array = [textLeft, textTop, box.width - textRight, box.height - textBottom];
                        if (Math.max.apply(null, pads) - Math.min.apply(null, pads) > 1)
                            trace("SETTINGS RESULT fail: Vulkan options: the hint's padding differs by side (" + pads + ")");
                        // "+" and "-" in a column of their own: both lines' texts start at one x, each sign on its
                        // text's line (the same y: the same format, the same baseline)
                        var signed:Array = [];
                        for each (var sf:TextField in fields)
                        {
                            if (sf.text != "+" && sf.text != "-") continue;
                            for each (var bf:TextField in fields)
                                if (bf != sf && bf.y == sf.y) signed.push(bf);
                        }
                        if (signed.length != 2 || signed[0].x != signed[1].x)
                            trace("SETTINGS RESULT fail: Vulkan options: the hint's \"+\" and \"-\" lines' texts start apart ("
                                + signed.map(function (f:*, ...rest):String { return f.text + " at " + f.x; }) + ")");
                        else
                            trace("SETTINGS hint signed lines' texts at x " + signed[0].x + ": " + signed[0].text + " | " + signed[1].text);
                        trace("SETTINGS hint " + Math.round(placed.width) + "x" + Math.round(placed.height)
                            + " under its option (" + Math.round(placed.top - at.bottom) + " px), padding " + pads);
                        // the pointer's x a player's would have on the box (Ruffle's pointer is not on it)
                        tip.x = at.left + 12 + 16;
                    }
                    trace("SETTINGS SHOT hint" + (tip == null ? " (no tip shown)" : ""));
                }
                if (frames == 480)
                {
                    vulkanControl(settings, "_srp_dxvk_low_latency").dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT, false));
                    settings.closePanel();
                    // the Renderer list open, for the comparison with the panel's art
                    settings.settings_content.getChildByName("_srp_renderer").open();
                }
                if (frames == 500) trace("SETTINGS SHOT renderer-open");
                if (frames == 540) settings.settings_content.getChildByName("_srp_renderer").close();
                if (frames == 550)
                {
                    // Cancel, as a player would, what the earlier tabs left pending: checkGraphics leaves the
                    // Graphics tab in the frame it bound it (a player cannot), and that tab's stock lists and
                    // steppers tell their bound values a frame later, on the gameplay tab, as changes. With
                    // nothing pending Cancel is Exit, which would close Settings.
                    if (settings.btn_accept.enabled) click(settings.btn_cancel);
                    var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
                    var texts:Array = JSON.parse(loaderInfo.parameters.texts) as Array;
                    // the controls tab, after the gameplay tab's screenshots (its stock stepper takes a
                    // value of its own at a later visit, which a test player's tab bar cannot avoid)
                    try
                    {
                        checkControls(Object(loader.content), settings, texts, domain);
                        trace("SETTINGS controls pass");
                        checkBorders(Object(loader.content), settings, texts, domain);
                        trace("SETTINGS borders pass");
                        checkApplyCancel(Object(loader.content), settings, texts, domain);
                        trace("SETTINGS apply-cancel pass");
                    }
                    catch (error:Error)
                    {
                        trace("SETTINGS RESULT fail: " + error.message);
                    }
                    controls(Object(loader.content), settings, domain, 1.25);
                    Object(loader.content).srp_check_option("srp_mouse_vertical_locked", texts[0][17], "1");
                    Object(loader.content).srp_slider_option("srp_mouse_vertical", texts[0][18], "100");
                }
                if (frames == 580) trace("SETTINGS SHOT controls-off");
                if (frames == 590)
                {
                    settings.settings_content.getChildByName("_srp_mouse_vertical_locked").selected = false;
                    settings.settings_content.getChildByName("_srp_mouse_vertical").slider.value = 2.35;
                }
                if (frames == 620) trace("SETTINGS SHOT controls-on");
            });
        }

        // A visible control's or text's top and bottom in the tab content: a checkbox's box and drawn
        // label (its label's field runs on below), a text's drawn lines, a list's or slider's own height.
        // Patch 219's weapon view (SrpWeaponView): hidden until the exe's answers; then the tab's standard button
        // (SetingsButton, the Optimal button's width) under the field of view, in the right column, above the
        // window's bottom; its window in the Settings window's skin (SrpKeysWindow's: SrpSettingsGround's frame, the
        // title in the Settings' title look, the close button) at the screen's centre, every control inside its
        // frame, none over the next, the stock slider and checkbox in the tab's look (the World FOV slider's label
        // format, the HUD checkboxes' size); every dictionary's labels and the distance's note inside it; the
        // distance (-20 to 50) and its value in cm with a sign; a move pending until Apply (the exe's calls: the value in its steps), Cancel
        // putting the saved value back and closing it; the checkbox greying the three angles; the close button and
        // Esc closing it; the same at the movie scaled 1.5 (the UI scale above 1080p, MainMenu.onStageResize).
        private function checkWeaponView(root:*, settings:*, content:MovieClip, texts:Array):void
        {
            var button:* = content.getChildByName("_srp_weapon_view");
            var window:* = settings.getChildByName("_srp_weapon_view_window");
            require(button != null && window != null && !button.visible && !window.visible,
                "weapon view: hidden until the exe answers");
            var names:Array = ["srp_weapon_fov", "srp_weapon_fov_aimed", "srp_weapon_fov_scope", "srp_sight_distance"];
            var labels:Array = [38, 39, 40, 42];
            var answers:Array = [["65", "40", "100", "1"], ["325", "200", "650", "10"], ["3250", "1625", "3250", "100"],
                ["0", "-20", "50", "1"]];
            var answer:Function = function(t:Array):void {
                root.srp_weapon_view_texts(t[37], t[43], t[44], t[48], t[45], t[46], t[47], "Default settings", "Close");
                root.srp_check_option("srp_weapon_fov_world", t[41], "0");
                for (var n:int = 0; n < 4; ++n)
                {
                    root.srp_slider_option(names[n], t[labels[n]], answers[n][0], answers[n][1], answers[n][2], answers[n][3]);
                }
            };
            answer(texts[0]);
            var stockButton:* = new (loader.contentLoaderInfo.applicationDomain.getDefinition("SetingsButton") as Class)();
            require(button.visible && button.label == texts[0][37] && !window.visible && !settings.btn_accept.enabled
                && getQualifiedClassName(button) == getQualifiedClassName(stockButton) && near(button.width, 127),
                "weapon view: the tab's standard button labelled " + button.label + " (" + getQualifiedClassName(button)
                + ", " + button.width + " wide), closed, nothing pending");
            var fov:* = content.getChildByName("_srp_fov");
            var bottom:Number = content.bottomContainer.getBounds(content).bottom;
            var at:Rectangle = button.getBounds(content);
            require(at.top >= fov.getBounds(content).bottom - 1 && at.bottom <= bottom,
                "weapon view: the button under the field of view, above the window's bottom (" + at + ", " + bottom + ")");
            click(button);
            require(window.visible, "weapon view: the button opens its window");
            var sliders:Array = names.map(function(name:String, ...rest):* { return window.sliders[name]; });
            var box:* = window.box;
            var values:Array = [65, 32.5, 32.5, 0];
            for (var i:int = 0; i < 4; ++i)
            {
                require(sliders[i].visible && close(sliders[i].selectedIndex, values[i]),
                    names[i] + ": shown at " + values[i] + " (" + sliders[i].selectedIndex + ")");
            }
            require(sliders[3].textFieldValue.text == "0 cm" && close(sliders[3].slider.minimum, -20)
                && close(sliders[3].slider.maximum, 50), "the sight distance -20 to 50, its value in cm: "
                + sliders[3].textFieldValue.text);
            require(close(sliders[2].slider.minimum, 16.25) && close(sliders[2].slider.maximum, 32.5)
                && close(sliders[1].slider.snapInterval, 0.5), "the scope slider 16.25 to 32.5, the sights' snap 0.5");
            // the tab's look: the World FOV slider's label format, the HUD checkboxes' size, the Settings' title
            var heading:Object = fov.textField.getTextFormat();
            for each (var slider:* in sliders)
            {
                var format:Object = slider.textField.getTextFormat();
                require(format.font == heading.font && format.size == heading.size && format.color == heading.color
                    && slider.textField.filters.length == fov.textField.filters.length && slider.scaleX == 1,
                    slider.name + ": its label in World FOV's look");
            }
            var hud:* = content.getChildByName("_srp_hide_scores");
            require(Math.abs(box.width - hud.width) < 1 && Math.abs(box.height - hud.height) < 1,
                "the checkbox the HUD group's size (" + box.width + "x" + box.height + ", " + hud.width + "x" + hud.height + ")");
            var title:TextField = window.getChildByName("_srp_weapon_view_window_panel").getChildByName("_srp_weapon_view_window_title");
            var stockTitle:Object = settings.textFieldLabel.getTextFormat();
            require(title.text == texts[0][37] && title.getTextFormat().font == stockTitle.font, "the window's title in the Settings' title font: " + title.text);
            var inside:Function = function(when:String):void {
                var panel:* = window.getChildByName("_srp_weapon_view_window_panel");
                var area:Rectangle = window.frame.getBounds(stage);
                require(area.left >= 0 && area.top >= 0 && area.right <= stage.stageWidth && area.bottom <= stage.stageHeight,
                    when + ": the window on the screen (" + area + ")");
                // two columns: the preview's (its tabs, the picture) left of the controls'
                var columns:Array = [[window.tabs[0], window.preview.frame],
                    [sliders[0], sliders[1], sliders[2], box, sliders[3], window.note, window.resetButton, window.applyButton]];
                var inner:Rectangle = new Rectangle(area.left + 6, area.top + 39 * panel.scaleY, area.width - 12,
                    area.height - (39 + 6) * panel.scaleY);
                for each (var rows:Array in columns)
                {
                    for (var k:int = 0; k < rows.length; ++k)
                    {
                        var r:Rectangle = rows[k].getBounds(stage);
                        require(r.left >= inner.left && r.right <= inner.right + 1 && r.top >= inner.top - 1 && r.bottom <= inner.bottom + 1,
                            when + ": " + rows[k].name + " inside the frame (" + r + " in " + inner + ")");
                        if (k > 0)
                        {
                            require(rows[k - 1].getBounds(stage).bottom <= r.top + 1, when + ": " + rows[k - 1].name + " over " + rows[k].name);
                        }
                    }
                }
                var right:Number = Math.max(window.tabs[3].getBounds(stage).right, window.preview.frame.getBounds(stage).right);
                // Close beside Apply, on its row, inside the frame
                var apply:Rectangle = window.applyButton.getBounds(stage), shut:Rectangle = window.closeButton2.getBounds(stage);
                require(shut.left >= apply.right - 1 && Math.abs(shut.top - apply.top) <= 2 && shut.right <= inner.right + 1
                    && shut.bottom <= inner.bottom + 1, when + ": Close beside Apply, inside the frame (" + shut + ", " + apply + ")");
                for each (var control:* in columns[1])
                {
                    require(right <= control.getBounds(stage).left + 1, when + ": the preview's column left of " + control.name);
                }
                require(window.preview.frame.width >= 799, when + ": the preview 800 wide (" + window.preview.frame.width + ")");
                // the first label's text at the picture's top; the tabs centred over the picture
                var picture:Rectangle = window.preview.frame.getBounds(stage);
                // (a text field's text starts 2 px under its top)
                var labelTop:Number = sliders[0].textField.getBounds(stage).top + 2 * panel.scaleY;
                require(Math.abs(labelTop - picture.top) <= 2 * panel.scaleY, when + ": the first label at the picture's top ("
                    + labelTop + ", " + picture.top + ")");
                var tabsSpan:Rectangle = window.tabs[0].getBounds(stage).union(window.tabs[3].getBounds(stage));
                require(Math.abs((tabsSpan.left + tabsSpan.right) / 2 - (picture.left + picture.right) / 2) <= 2,
                    when + ": the tabs centred over the picture (" + tabsSpan + ", " + picture + ")");
            };
            inside("at 1280x720");
            checkPreview(window, sliders, box, texts);
            // every dictionary's labels and note inside the window
            for each (var row:Array in texts)
            {
                answer(row);
                click(button);
                click(button);
                var room:Number = window.note.x + window.note.width;
                for (i = 0; i < 4; ++i)
                {
                    var end:Number = sliders[i].x + sliders[i].textField.x + sliders[i].textField.textWidth;
                    require(end < room, row[labels[i]] + " inside the window (" + end + " of " + room + ")");
                }
                box.validateNow();
                var boxEnd:Number = box.x + box.textField.x + box.textField.textWidth;
                require(boxEnd < room, row[41] + " inside the window (" + boxEnd + " of " + room + ")");
                require(window.note.numLines <= 2 && window.note.text == row[43], row[43] + ": the note in two lines at most");
                // every value a slider shows, in this dictionary's unit, inside its field with the margin the
                // game's Scaleform needs (it measured "-16 cm" wider than Ruffle: "-16 cr"), the field inside the
                // window's frame
                var frameRight:Number = window.getChildByName("_srp_weapon_view_window_panel").width - 6 - 4;
                for (i = 0; i < 4; ++i)
                {
                    var field:TextField = sliders[i].textFieldValue;
                    var kept:String = field.text;
                    for each (var sample:String in window.samples(names[i]))
                    {
                        field.text = sample;
                        require(field.textWidth + 10 <= field.width + 0.01 && !field.wordWrap && field.numLines == 1,
                            names[i] + ": " + sample + " in its field with 10 px to spare (" + field.textWidth + " of "
                            + field.width + ")");
                    }
                    field.text = kept;
                    var fieldRight:Number = sliders[i].x + field.x + field.width;
                    require(fieldRight <= frameRight, names[i] + ": its value field inside the frame (" + fieldRight + " of "
                        + frameRight + ")");
                }
                require(window.withUnit(-16) == row[44].split("%1$s").join("-16"), "-16 in the dictionary's unit: "
                    + window.withUnit(-16));
                require(button.textField.textWidth + 4 < button.textField.width * button.scaleX || button.width > 127,
                    row[37] + " fits the button");
            }
            answer(texts[0]);
            inside("every dictionary shown, back in the first");
            window.close();
            // a move pending until Apply, Cancel putting it back and closing it
            var calls:Array = [];
            var exe:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("SrpExe") as Class;
            exe.standIn = function(name:String, value:String):void { calls.push(name + "=" + value); };
            click(button);
            sliders[1].slider.value = 52;
            require(settings.btn_accept.enabled, "the sights' angle moved to 52: a change");
            click(settings.btn_cancel);
            require(close(sliders[1].selectedIndex, 32.5) && !settings.btn_accept.enabled && !window.visible,
                "Cancel: 32.5 back, closed");
            click(button);
            sliders[1].slider.value = 52;
            sliders[3].slider.value = -5;
            require(sliders[3].textFieldValue.text == "-5 cm", "the sight distance's value in cm: " + sliders[3].textFieldValue.text);
            sliders[3].slider.value = 25;
            require(sliders[3].textFieldValue.text == "+25 cm", "the sight distance's value in cm, a sign: "
                + sliders[3].textFieldValue.text);
            require(settings.closePanel() && !window.visible && settings.btn_accept.enabled,
                "Esc closes the window, its changes still pending");
            click(settings.btn_accept);
            require(calls.indexOf("srp_weapon_fov_aimed=520") >= 0 && calls.indexOf("srp_sight_distance=25") >= 0
                && !settings.btn_accept.enabled && !window.visible,
                "Apply: the exe given 520 tenths and 25 cm (" + calls + ")");
            exe.standIn = null;
            root.srp_slider_option(names[1], texts[0][39], "520", "200", "650", "10");
            root.srp_slider_option(names[3], texts[0][42], "25", "-20", "50", "1");
            require(close(sliders[1].selectedIndex, 52) && close(sliders[3].selectedIndex, 25) && !settings.btn_accept.enabled,
                "the exe's answers keep 52 and 25, nothing pending");
            // Default: revision 74's values (65, 32.5, 32.5, off, 0 cm), pending until Apply, the preview at once
            click(button);
            box.selected = true;
            sliders[2].slider.value = 20;
            calls.length = 0;
            exe.standIn = function(name:String, value:String):void { calls.push(name + "=" + value); };
            click(window.resetButton);
            var held:* = window.preview.drawn[1];
            require(!box.selected && close(sliders[0].selectedIndex, 65) && close(sliders[1].selectedIndex, 32.5)
                && close(sliders[2].selectedIndex, 32.5) && close(sliders[3].selectedIndex, 0) && sliders[1].alpha == 1
                && settings.btn_accept.enabled && calls.length == 0 && window.visible,
                "Default: 65, 32.5, 32.5, off, 0 cm, pending, nothing sent yet (" + calls + ")");
            require(window.preview.shown == 1 && close(held.held, 32.5) && held.alpha == 1 && window.preview.drawn.length == 2,
                "Default: the preview at once, the iron sights at 32.5 and 0 cm (" + held.held + ")");
            // the window's Apply (the Settings' Apply button's symbol and label): its own values saved, the window
            // open, another tab's pending change left pending (a HUD checkbox), then nothing pending here
            var Accept:Class = Object(settings.btn_accept).constructor as Class;
            var hide:* = content.getChildByName("_srp_hide_scores");
            hide.selected = !hide.selected;
            require(window.applyButton is Accept && window.applyButton.label == settings.btn_accept.label && window.applyButton.enabled,
                "the window's Apply the Settings' (" + window.applyButton.label + "), enabled");
            click(window.applyButton);
            // the values that differ from the saved ones (52, 25; the checkbox and the scopes' were saved at theirs)
            require(calls.length == 2 && calls.indexOf("srp_weapon_fov_aimed=325") >= 0 && calls.indexOf("srp_sight_distance=0") >= 0
                && window.visible && !window.applyButton.enabled && settings.btn_accept.enabled,
                "the window's Apply: the exe given 325 tenths and 0 cm only, the window open, the HUD change still pending (" + calls + ")");
            hide.selected = !hide.selected;
            require(!settings.btn_accept.enabled, "the HUD change taken back: nothing pending");
            window.close();
            exe.standIn = null;
            root.srp_slider_option(names[1], texts[0][39], "325", "200", "650", "10");
            root.srp_slider_option(names[3], texts[0][42], "0", "-20", "50", "1");
            click(button);
            box.selected = true;
            require(sliders[0].alpha < 1 && sliders[1].alpha < 1 && sliders[2].alpha < 1 && sliders[3].alpha == 1
                && settings.btn_accept.enabled, "the checkbox ticked: the three angles greyed, the distance not, a change");
            click(settings.btn_cancel);
            require(!box.selected && sliders[0].alpha == 1 && !settings.btn_accept.enabled, "Cancel: unticked, the angles back");
            root.srp_slider_option(names[1], texts[0][39], "325", "200", "650", "10");
            root.srp_slider_option(names[3], texts[0][42], "-3", "-20", "50", "1");
            require(close(sliders[3].selectedIndex, -3) && sliders[3].textFieldValue.text == "-3 cm", "a saved -3 cm shown");
            root.srp_slider_option(names[3], texts[0][42], "0", "-20", "50", "1");
            root.srp_slider_option(names[2], texts[0][40], "3300", "1625", "3250", "100");
            require(close(sliders[2].selectedIndex, 32.5), "an answer out of its range is ignored");
            click(button);
            click(window.getChildByName("_srp_weapon_view_window_panel").getChildByName("_srp_weapon_view_window_close"));
            require(!window.visible, "the close button closes it");
            // the UI scale (MainMenu scales the whole movie above 1080p): the window on the screen, its rows in place
            var was:Number = root.scaleX;
            root.scaleX = root.scaleY = 1.5;
            click(button);
            inside("scaled 1.5");
            window.close();
            root.scaleX = root.scaleY = was;
            trace("SETTINGS weapon view pass: the button at " + button.x + "," + button.y + ", " + button.width + " wide");
        }

        // The preview (SrpWeaponPreview): its tabs the Settings window's, the one shown selected and drawn so, the
        // slider being moved picking its view; the gun's layer filling the pane at 32.5 degrees and
        // tan(16.25) / tan(a / 2) of it at a, the world at the World FOV's angle for the sight; the checkbox
        // the gun at the world's angle; the distance two renders crossfaded; every dictionary's tab names
        // inside their buttons with the game's margin.
        private function checkPreview(window:*, sliders:Array, box:*, texts:Array):void
        {
            var preview:* = window.preview;
            var Preview:* = loader.contentLoaderInfo.applicationDomain.getDefinition("SrpWeaponPreview");
            // the gun's layers the last draw drew (the world is the first), each {scale, alpha}
            var layer:Function = function():Array {
                return preview.drawn.slice(1);
            };
            var press:Function = function(tab:*):void {
                tab.dispatchEvent(new (loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class)("buttonClick"));
            };
            // the tabs: Hip, Iron sights, Red dot, Scope
            sliders[2].slider.value = 20;
            require(preview.shown == Preview.SCOPE && window.tabs[3].selected && !window.tabs[1].selected,
                "the scope slider moved: the scope view, its tab selected");
            var TabClass:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("InventoryTabButton") as Class;
            require(window.tabs[3] is TabClass && window.tabs[3].currentLabel != window.tabs[1].currentLabel,
                "the tabs the Settings window's (InventoryTabButton), the selected one drawn in its own state ("
                + window.tabs[3].currentLabel + ", " + window.tabs[1].currentLabel + ")");
            var shown:Array = layer();
            require(shown.length == 1 && shown[0].made == Preview.TIERS[3][1] && Math.abs(shown[0].scale - Preview.scaleOf(Preview.TIERS[3][1], 20)) < 1e-3,
                "the scope at 20 degrees: its narrower layer (" + shown[0].made + ") scaled to it (" + (shown.length ? shown[0].scale : -1) + ")");
            require(preview.drawn[0].made == 20 && Math.abs(preview.drawn[0].scale - Preview.scaleOf(20, Preview.worldAngle(65, 0.25))) < 1e-3,
                "the scope's world at the 1P69's 16.25 degrees");
            // the hip slider: the hip's view, its layer the narrowest tier at or over the angle; its world the
            // 100 degree capture past 60 (World FOV 65 at the hip), the 60 one up to it (the iron sights' 59.1)
            sliders[0].slider.value = 90;
            shown = layer();
            require(preview.shown == Preview.HIP && window.tabs[0].selected && shown.length == 1 && shown[0].made == Preview.TIERS[0][0]
                && Math.abs(shown[0].scale - Preview.scaleOf(Preview.TIERS[0][0], 90)) < 1e-3 && preview.drawn[0].made == 100
                && Preview.tierOf(0, 100) == 0 && Preview.tierOf(0, 40) == 2,
                "the hip slider moved to 90: the hip's view, its " + Preview.TIERS[0][0] + " layer (" + (shown.length ? shown[0].made : -1) + "), the 100 degree world at World FOV 65 (" + preview.drawn[0].made + ")");
            sliders[0].slider.value = 65;
            sliders[1].slider.value = 52;
            require(preview.shown == Preview.IRON && window.tabs[1].selected, "the sights' slider moved: the iron sights' view");
            shown = layer();
            // the narrowest tier at or over the angle, scaled to it: 52 is the iron sights' third tier
            require(shown.length == 1 && shown[0].made == Preview.TIERS[1][2] && shown[0].made >= 52 && preview.drawn[0].made == 60
                && Math.abs(shown[0].scale - Preview.scaleOf(shown[0].made, 52)) < 1e-3
                && Preview.tierOf(1, 94.8) == 0 && Preview.tierOf(1, 74) == 1 && Preview.tierOf(1, 20) == 4 && Preview.tierOf(2, 65) == 0
                && Preview.tierOf(3, 16.25) == 1,
                "the iron sights at 52 degrees: the layer (" + (shown.length ? shown[0].made + ", " + shown[0].scale : -1) + ")");
            sliders[3].slider.value = 10;
            shown = layer();
            require(shown.length == 2 && Math.abs(shown[1].alpha - 0.4) < 0.02, "10 cm: the 0 and +25 cm renders crossfaded ("
                + shown.length + ")");
            box.selected = true;
            window.refresh();
            shown = layer();
            var world:Number = Preview.worldAngle(65, 0.909);
            require(shown[0].made == Preview.TIERS[1][Preview.tierOf(1, world)] && Math.abs(shown[0].scale - Preview.scaleOf(shown[0].made, world)) < 1e-3, "the checkbox: the gun at the world's "
                + world + " degrees");
            box.selected = false;
            press(window.tabs[2]);
            require(preview.shown == Preview.RED_DOT && window.tabs[2].selected, "the red dot's tab: its view");
            press(window.tabs[0]);
            require(preview.shown == Preview.HIP && window.tabs[0].selected, "the hip's tab: its view");
            sliders[1].slider.value = 32.5;
            sliders[2].slider.value = 32.5;
            sliders[3].slider.value = 0;
            var tabKeys:Array = [48, 45, 46, 47];
            for each (var row:Array in texts)
            {
                for (var t:int = 0; t < 4; ++t)
                {
                    var tab:* = window.tabs[t];
                    tab.label = row[tabKeys[t]];
                    tab.validateNow();
                    require(tab.textField.textWidth + 10 <= tab.textField.width * tab.scaleX + 0.01, row[tabKeys[t]]
                        + " in its tab with 10 px to spare (" + tab.textField.textWidth + " of " + tab.textField.width * tab.scaleX + ")");
                }
            }
            // "Default settings" and "Close": the game's own texts (st_options_default_controls, st_close) of
            // every dictionary, in their buttons with 10 px to spare, inside the frame
            var stock:Array = [["Default settings", "Close"], ["Базові налаштунки", "Закрити"], ["Базовые настройки", "Закрыть"],
                ["Basis Einstellungen", "Schließen"], ["Ustawienia domyślne", "Zamknij"], ["Podrazumevana podešavanja", "Zatvori"],
                ["Zadane postavke", "Zatvori"], ["Výchozí nastavení", "Zavřít"], ["Alapbeállítások", "Bezárás"],
                ["Oletusasetukset", "Sulje"], ["Базавыя налады", "Закрыць"], ["Configurações padrões", "Fechar"]];
            var first:Array = texts[0];
            for each (var pair:Array in stock)
            {
                window.answerTexts([first[37], first[43], first[44], first[48], first[45], first[46], first[47], pair[0], pair[1]]);
                window.close();
                click(window.button);
                var frameBox:Rectangle = window.frame.getBounds(stage);
                for each (var b:* in [window.resetButton, window.applyButton, window.closeButton2])
                {
                    var r:Rectangle = b.getBounds(stage);
                    require(b.textField.textWidth + 10 <= b.textField.width * b.scaleX + 0.01 && r.right <= frameBox.right - 6,
                        b.label + " in its button with 10 px to spare, inside the window (" + b.textField.textWidth + " of "
                        + b.textField.width * b.scaleX + ", " + r.right + " of " + frameBox.right + ")");
                }
            }
            window.answerTexts([first[37], first[43], first[44], first[48], first[45], first[46], first[47], "Default settings", "Close"]);
            trace("SETTINGS weapon view preview pass");
        }

        private function span(item:*):Array
        {
            if (item is TextField)
                return [item.y, item.y + TextField(item).textHeight + 4];
            if (item.hasOwnProperty("textField") && item.textField != null && item.hasOwnProperty("selected"))
                return [item.y, item.y + Math.max(item.textField.y + item.textField.textHeight + 4, 26)];
            var bounds:Rectangle = item.getBounds(item.parent);
            return [bounds.top, bounds.bottom];
        }

        // Equal slider values (a slider keeps n x its snap, not the decimal).
        private static function close(a:Number, b:Number):Boolean
        {
            return Math.abs(a - b) < 1e-6;
        }

        // Equal places (x and y are kept in twips, 1/20 px).
        private static function near(a:Number, b:Number):Boolean
        {
            return Math.abs(a - b) < 0.1;
        }

        // The timeline's own places of the gameplay tab, from a new instance of its class (Settings has
        // moved the shown one's).
        private function stockOf(content:MovieClip):Object
        {
            var fresh:* = new (Object(content).constructor as Class)();
            fresh.gotoAndStop(1);
            return {gap: fresh.s_quest_propgress.y - fresh._setter_static_minimap_position.y,
                step: fresh._setter_message.y - fresh._setter_invite.y,
                leftFirst: fresh._setter_invite.y - fresh.s_friends.y,
                rightFirst: fresh._setter_static_cross.y - fresh.s_cross.y,
                dropdown: fresh._setter_static_minimap_position.y - fresh._setter_static_minimap.y,
                dropdownX: fresh._setter_static_minimap_position.x - fresh._setter_static_minimap.x,
                rightHeading: fresh.s_cross.x, rightControl: fresh._setter_static_cross.x};
        }

        // The gameplay tab's two columns: on the left "Friends:", then Language (no note of its own: the
        // window's restart note is beside Apply); on the right "HUD:": the crosshair list, the hit marker list, Hide player scores,
        // Hide quests (the stock quest progress checkbox), Static minimap (the stock fixed minimap
        // checkbox), the minimap position list. Not shown: the stock "Crosshair:" and "Quest progress:"
        // headings, the static crosshair checkbox, the quest progress transparency slider. Each heading
        // at its column's heading x, the controls at its controls' x (a list one further, as the
        // timeline has them), spaced as the tab's own; nothing overlapping in a column, everything above
        // the window's bottom; every dictionary's texts inside their column.
        private function checkLayout(content:MovieClip, boxes:Array, texts:Array, stock:Object, when:String):void
        {
            var c:* = content;
            var heading:TextField = content.getChildByName("_srp_check_group") as TextField;
            var menu:* = content.getChildByName("_srp_language");
            var cross:* = content.getChildByName("_srp_crosshair");
            var hits:* = content.getChildByName("_srp_hit_markers");
            var language:TextField = null;
            for (var i:int = 0; i < content.numChildren; ++i)
            {
                var t:TextField = content.getChildAt(i) as TextField;
                if (t != null && t.visible && t.text == texts[0][3]) language = t;
                require(t == null || t.text != texts[0][4], when + ": no restart note in the tab");
            }
            require(language != null && cross != null, when + ": the Language heading and the crosshair list there");
            var fov:* = content.getChildByName("_srp_fov");
            var left:Array = [c.s_friends, c._setter_invite, c._setter_message, c._set_censure, c._only_friends, c._no_in_batle,
                c._hide_spam, language, menu];
            // the tank's checkbox (patch 252) last: a step under the list, as a checkbox under a list
            var tank:* = content.getChildByName("_" + TANK);
            left.push(tank);
            require(near(tank.x, c._setter_invite.x)
                && near(tank.y, menu.y + stock.step),
                when + ": the tank's checkbox at Friends' edge a step under the Language list (" + tank.x + "," + tank.y + ")");
            // Names on map and Names on minimap (the last boxes) with the map's rows, over Static minimap
            var right:Array = [heading, cross, hits, boxes[0], c._setter_static_show_quests, boxes[1], boxes[2], c._setter_static_minimap,
                c._setter_static_minimap_position, fov];
            // the weapon view's button under the field of view, once the exe has answered (patch 219)
            var weaponButton:* = content.getChildByName("_srp_weapon_view");
            if (weaponButton != null && weaponButton.visible) right.push(weaponButton);
            var bottom:Number = c.bottomContainer.getBounds(content).bottom;
            for each (var column:Array in [left, right])
            {
                for (i = 0; i < column.length; ++i)
                {
                    require(column[i] != null && column[i].visible, when + ": item " + i + " of a column shown");
                    var here:Array = span(column[i]);
                    require(here[1] <= bottom, when + ": " + column[i].name + " above the window's bottom (" + bottom + "): " + here[1]);
                    if (i + 1 < column.length)
                    {
                        var next:Array = span(column[i + 1]);
                        require(here[1] <= next[0] + 1, when + ": " + column[i].name + " (" + here + ") over " + column[i + 1].name + " (" + next + ")");
                    }
                }
            }
            require(!c.s_cross.visible && !c._setter_static_cross.visible && !c.s_quest_propgress.visible && !c._slider_quest_alpha.visible,
                when + ": no \"Crosshair:\" or \"Quest progress:\" heading, no static crosshair checkbox, no transparency slider");
            // alignment
            require(near(language.x, c.s_friends.x) && near(menu.x, c._setter_invite.x + stock.dropdownX),
                when + ": Language under Friends' edges (its list one further)");
            require(near(heading.x, stock.rightHeading) && near(heading.y, c.s_friends.y), when + ": the HUD heading where Crosshair's was");
            for each (var control:* in boxes.concat([c._setter_static_show_quests, c._setter_static_minimap]))
            {
                require(near(control.x, stock.rightControl), when + ": " + control.name + " at the right controls' x");
            }
            require(near(cross.x, stock.rightControl + stock.dropdownX) && near(hits.x, stock.rightControl + stock.dropdownX)
                && near(c._setter_static_minimap_position.x, stock.rightControl + stock.dropdownX),
                when + ": the right column's lists one further");
            // spacing: as the tab's own
            require(near(language.y - c._hide_spam.y, stock.gap) && near(menu.y - language.y, stock.leftFirst),
                when + ": Language the tab's gap under Friends, its list as Friends' first checkbox");
            // the field of view, the right column's last group: the stock slider (its size), its label a heading
            // at the headings' x, the tab's gap under the minimap list (as Language under Friends' last row),
            // in the headings' look: Language's format (font, size, colour, weight) and filters
            require(near(fov.x + fov.textField.x, stock.rightHeading)
                && near(fov.y + fov.textField.y, c._setter_static_minimap_position.y + stock.gap)
                && near(fov.slider.width, new (loader.contentLoaderInfo.applicationDomain.getDefinition("SrvOptionSlider") as Class)().slider.width)
                && fov.scaleX == 1 && fov.scaleY == 1 && near(fov.slider.x, 17),
                when + ": the field of view the stock slider, its heading the tab's gap under the minimap list (" + fov.y + ")");
            var mine:Object = fov.textField.getTextFormat(), theirs:Object = language.getTextFormat();
            require(mine.color == theirs.color && mine.size == theirs.size && mine.font == theirs.font && mine.bold == theirs.bold
                && fov.textField.embedFonts == language.embedFonts && fov.textField.filters.length == language.filters.length,
                when + ": the field of view's heading in Language's look (colour " + Number(mine.color).toString(16) + " / "
                + Number(theirs.color).toString(16) + ", size " + mine.size + " / " + theirs.size + ", font " + mine.font + " / "
                + theirs.font + ", filters " + fov.textField.filters.length + " / " + language.filters.length + ")");
            require(near(cross.y - heading.y, stock.rightFirst), when + ": the crosshair list under the heading as Crosshair's first control was");
            var steps:Array = [cross, hits, boxes[0], c._setter_static_show_quests, boxes[1], boxes[2], c._setter_static_minimap];
            for (i = 1; i < steps.length; ++i)
            {
                require(near(steps[i].y - steps[i - 1].y, stock.step), when + ": the HUD rows a step apart (" + steps[i].name + ")");
            }
            require(near(c._setter_static_minimap_position.y - c._setter_static_minimap.y, stock.dropdown),
                when + ": the minimap list as the timeline has it");
            require(!c.bottomContainer.visible, when + ": no bottom panel across the columns");
            // every dictionary's texts inside their columns
            var leftEnd:Number = stock.rightHeading - 10, rightEnd:Number = stock.rightHeading + c.s_friends.width;
            var labelled:Array = [[c._setter_static_show_quests, 5], [c._setter_static_minimap, 9]];
            for (i = 0; i < boxes.length; ++i)
            {
                labelled.push([boxes[i], LABELS[i]]);
            }
            for each (var row:Array in texts)
            {
                for each (var pair:Array in labelled)
                {
                    var shown:String = pair[0].label;
                    pair[0].label = row[pair[1]];
                    pair[0].validateNow();
                    var end:Number = pair[0].x + pair[0].textField.x + pair[0].textField.textWidth;
                    pair[0].label = shown;
                    pair[0].validateNow();
                    require(end < rightEnd, when + ": " + row[pair[1]] + " ends in the right column (" + rightEnd + "): " + end);
                }
                var was:String = heading.text;
                heading.text = row[2];
                require(heading.x + heading.textWidth < rightEnd, when + ": " + row[2] + " ends in the right column");
                heading.text = was;
                was = language.text;
                language.text = row[3];
                require(language.x + language.textWidth < leftEnd, when + ": " + row[3] + " ends in the left column");
                language.text = was;
                was = tank.label;
                tank.label = row[TANK_LABEL];
                tank.validateNow();
                var tankEnd:Number = tank.x + tank.textField.x + tank.textField.textWidth;
                var tankBottom:Number = tank.y + tank.textField.y + tank.textField.textHeight;
                tank.label = was;
                tank.validateNow();
                require(tankEnd < leftEnd && tankBottom <= bottom, when + ": " + row[TANK_LABEL] + " in the left column ("
                    + tankEnd + " of " + leftEnd + "), above the window's bottom (" + tankBottom + " of " + bottom + ")");
                was = fov.textField.text;
                fov.textField.text = row[29] + ":";
                require(fov.textField.textWidth + 4 <= fov.textField.width
                    && fov.x + fov.textFieldValue.x + fov.textFieldValue.width < rightEnd,
                    when + ": " + row[29] + " fits the field of view's heading, its value in the right column");
                fov.textField.text = was;
            }
            trace("SETTINGS layout " + when + ": left Friends " + c.s_friends.y + ", Language " + language.y + " (list " + menu.y
                + "), tank " + tank.y + ", to " + span(left[left.length - 1])[1]
                + "); right HUD " + heading.y
                + " (crosshair " + cross.y + ", hit markers " + hits.y + ", " + boxes.map(function(b:*, ...rest):Number { return b.y; }).join(", ") + ", quests " + c._setter_static_show_quests.y
                + ", minimap " + c._setter_static_minimap.y + ", position " + c._setter_static_minimap_position.y
                + ", field of view " + (fov.y + fov.textField.y) + ", to "
                + span(right[right.length - 1])[1] + "); bottom " + bottom);
        }

        // A player's pick in a list: the list open, the choice, closed (a CLIK dropdown tells its change
        // only while open).
        private static function pick(list:*, index:int):void
        {
            list.open();
            list.selectedIndex = index;
            list.close();
        }

        // The crosshair list's choice and the stock static crosshair checkbox behind it.
        private function crosshair(content:MovieClip):Array
        {
            var cross:* = content.getChildByName("_srp_crosshair");
            return [cross.selectedIndex, Object(content)._setter_static_cross.selected];
        }

        // "Start oxygen tank on respawn" (patch 252): a toggle pending until Apply, Cancel putting the saved state
        // back, the exe's answer kept.
        private function checkTankToggle(root:*, settings:*, content:MovieClip):void
        {
            var box:* = content.getChildByName("_" + TANK);
            var toggle:Function = function():void {
                box.selected = !box.selected;
                box.dispatchEvent(new Event(Event.SELECT));
            };
            toggle();
            require(box.selected && settings.btn_accept.enabled, TANK + ": a toggle is a change (Apply enabled)");
            toggle();
            require(!box.selected && !settings.btn_accept.enabled, TANK + ": toggled back, nothing pending");
            toggle();
            click(settings.btn_cancel);
            require(!box.selected && !settings.btn_accept.enabled, TANK + ": Cancel puts the saved state (off) back");
            toggle();
            click(settings.btn_accept);
            require(box.selected && !settings.btn_accept.enabled, TANK + ": Apply saves it on");
            root.srp_check_option(TANK, texts[0][TANK_LABEL], "1");
            require(box.selected && !settings.btn_accept.enabled, TANK + ": the exe's answer (on) kept");
            toggle();
            click(settings.btn_accept);
            root.srp_check_option(TANK, texts[0][TANK_LABEL], "0");
            require(!box.selected && !settings.btn_accept.enabled, TANK + ": off again by Apply");
            trace("SETTINGS tank: " + TANK + " at " + box.x + "," + box.y + ", Apply and Cancel");
        }

        // The Graphics rows patch 83 gives a hint after the two checkboxes' (SrpVideoTab.HINTED, then the Renderer
        // list, Performance readout, 3D render scale and Occlusion culling), and where their texts are in `texts` (check.sh's keys, from GRAPHICS_HINT).
        private static const HINTED:Array = ["_fscr_resolution", "_fullscreen", "_antialias", "_overall_graphics",
            "_shadow_q", "_lighting_q", "_water_q", "_post_process",
            "_ao_q", "_particples_q", "_motion_blur", "_distance_detail", "_filtering", "_srp_renderer", "_srp_perf_readout", "_srp_render_scale",
            "_srp_occlusion"];
        private static const GRAPHICS_HINT:int = 76;
        private static const OCCLUSION_LABEL:int = 102;

        private function occlusionAnswer(t:Array, index:int):void
        {
            var root:* = loader.content;
            root.srp_check_option("srp_occlusion", t[OCCLUSION_LABEL], String(index), String(index),
                t[OCCLUSION_LABEL + 1], t[OCCLUSION_LABEL + 2]);
        }

        private function checkOcclusion(c:*):void
        {
            var detail:* = c._distance_detail;
            var picker:* = c.getChildByName("_srp_occlusion");
            require(picker.visible && picker.enabled && picker.alpha == 1
                && getQualifiedClassName(picker) == getQualifiedClassName(detail)
                && near(picker.x, detail.x) && near(picker.y - detail.y, detail.y - c._motion_blur.y)
                && near(picker.width, detail.width) && near(picker.height, detail.height),
                "Occlusion culling uses the Distance detail picker one quality step below it");
            for each (var t:Array in texts)
            {
                for (var index:int = 0; index < 2; index++)
                {
                    occlusionAnswer(t, index);
                    // The exe lists Accurate first. The picker puts it on the right in every language.
                    require(picker.selectedIndex == (index == 0 ? 1 : 0)
                        && picker.textField.text == t[OCCLUSION_LABEL]
                        && picker.textField.textWidth <= picker.textField.width - 3
                        && picker.textField2.text == t[OCCLUSION_LABEL + index + 1]
                        && picker.textField2.textWidth <= picker.textField2.width - 3,
                        "Occlusion culling label and choice fit: " + t[OCCLUSION_LABEL] + " "
                        + picker.textField.textWidth + "/" + picker.textField.width + " "
                        + picker.textField2.text + " " + picker.textField2.textWidth + "/" + picker.textField2.width);
                }
            }
            occlusionAnswer(texts[0], 0);
        }

        // "Reduce input lag" (exe patch 349, docs/notes/low-latency.md): its label's and hint's places in `texts`.
        private static const LOW_LATENCY:String = "srp_dxvk_low_latency";
        private static const LOW_LATENCY_LABEL:int = 22;
        private static const LOW_LATENCY_HINT:int = 32;

        private static const EFFECTS:Array = ["srp_sun_contact", "srp_specular_aa", "srp_baked_ao",
            "srp_wide_bloom", "srp_smooth_reflections", "srp_tone_mapping", "srp_hdr_output"];

        private function exercisePage(settings:*, labels:Array, hints:Array, choices:Array, notices:Array, hasHdr:Boolean):void
        {
            var root:* = loader.content;
            var c:* = settings.settings_content;
            var button:* = c.getChildByName("_srp_show_effects");
            var page:* = c.getChildByName("_srp_effects_page");
            var i:int;
            var preset:int = c._overall_graphics.selectedIndex;
            for (i = 0; i < 5; i++) root.srp_check_option(EFFECTS[i], labels[i], "0", "0");
            root.srp_check_option(EFFECTS[5], labels[5], "0", "0", labels[6], labels[7]);
            if (hasHdr) root.srp_check_option(EFFECTS[6], labels[8], "0", "0", choices[0], "100", "200", "300");
            else root.srp_check_option(EFFECTS[6], "", "0", "0");
            require(button.visible && near(button.y, c.button_optimal_video.y) && !page.visible, "Effects at preset baseline");
            require(c._select_monitor.visible && c._overall_graphics.visible, "Both graphics columns present");
            click(button);
            require(page.visible && !c._select_monitor.visible && !c._overall_graphics.visible &&
                !c.getChildByName("_srp_render_scale").visible && !c.button_optimal_video.visible,
                "The full page hides both columns");
            var detail:TextField = page.getChildByName("_srp_effect_detail");
            var timing:TextField = page.getChildByName("_srp_effect_timing");
            var cost:TextField = page.getChildByName("_srp_effect_cost");
            var benefit:TextField = page.getChildByName("_srp_effect_benefit");
            var title:TextField = page.getChildByName("_srp_effect_title");
            var last:Number = 32;
            var prior:Number;
            var step:Number;
            for (i = 0; i < EFFECTS.length; i++)
            {
                var row:* = page.getChildByName(EFFECTS[i] + "_row");
                var picker:* = row.picker;
                if (i == 6 && !hasHdr)
                {
                    require(!row.visible, "No HDR row on SDR");
                    break;
                }
                require(row.visible && picker.selectedIndex == 0, "Available picker " + i);
                picker.validateNow();
                var rect:Rectangle = row.getBounds(page);
                require(near(rect.x, 0) && rect.width <= 287 && rect.top >= last + 4 &&
                    rect.bottom <= button.y - 4, "Equal margins " + i + " " + rect + " below " + last);
                if (i == 1) step = row.y - prior;
                if (i >= 2) require(near(row.y - prior, step), "All rows on one step");
                prior = row.y;
                last = rect.bottom;
                row.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                require(title.text == picker.label && title.textHeight + 4 <= title.height &&
                    near(title.x, detail.x) && near(title.x + page.x, button.x), "Focused heading " + title.text);
                var hint:Array = hints[i].split("\n");
                require(timing.text == notices[i] && detail.text == hint[0] && benefit.text == hint[1].substr(2) &&
                    cost.text == hint[2].substr(2), "All three parts of the translated hint " + picker.label);
                require(detail.y + detail.height < benefit.y && benefit.y + benefit.height < cost.y &&
                    cost.y + cost.height <= timing.y - 12 && timing.y + timing.height <= button.y - 4,
                    "Help stays above Back " + picker.label + " (cost bottom " + (cost.y+cost.height) + ", timing " +
                    timing.y + ".." + (timing.y+timing.height) + " " + timing.text + ")");
                var originalIndex:int = picker.selectedIndex;
                for (var v:int = picker.dataProvider.length - 1; v >= 0; --v)
                {
                    picker.selectedIndex = v;
                    picker.validateNow();
                    require(picker.textField2.maxScrollV == 1 && picker.textField2.textHeight <= picker.textField2.height
                        && picker.textField2.textWidth + 2 <= picker.textField2.width, "Value fits " + picker.textField2.text);
                }
                picker.selectedIndex = originalIndex;
                picker.validateNow();
                for each (var field:TextField in [picker.textField, picker.textField2, detail, benefit, cost])
                {
                    require(field.textWidth <= field.width && field.textHeight <= field.height && field.maxScrollV == 1,
                        field.text + " fits " + field.width + "x" + field.height + " got " + field.textWidth + "x" + field.textHeight);
                }
            }
            require(!settings.btn_accept.enabled, "Going back to original values needs no Apply");
            var choice:* = page.getChildByName(EFFECTS[1] + "_row");
            var quick:* = choice.getChildByName(EFFECTS[1] + "_quick");
            quick.dispatchEvent(new MouseEvent(MouseEvent.CLICK, true));
            require(choice.picker.selectedIndex == 1 && settings.btn_accept.enabled, "One press enables Apply");
            click(button);
            require(!page.visible && c._overall_graphics.visible && c._select_monitor.visible &&
                settings.btn_accept.enabled, "Pending edit survives Back");
            click(settings.btn_cancel);
            require(choice.picker.selectedIndex == 0 && !settings.btn_accept.enabled, "Cancel reverts hidden edit");
            click(button);
            quick.dispatchEvent(new MouseEvent(MouseEvent.CLICK, true));
            click(settings.btn_accept);
            require(choice.picker.selectedIndex == 1 && !settings.btn_accept.enabled, "Apply saves the picker");
            root.srp_check_option(EFFECTS[1], labels[1], "1", "1");
            require(!settings.getChildByName("_srp_restart_note").visible, "Live option has no restart warning");
            root.srp_check_option(EFFECTS[5], labels[5], "1", "0", labels[6], labels[7]);
            require(settings.getChildByName("_srp_restart_note").visible && page.getChildByName("_srp_effect_note") == null,
                "An actual restart is shown beside Apply, the page has no note of its own");
            root.srp_check_option(EFFECTS[5], labels[5], "0", "0", labels[6], labels[7]);
            root.srp_check_option(EFFECTS[6], "", "0", "0");
            require(!page.getChildByName(EFFECTS[6] + "_row").visible, "Remove HDR on monitor change");
            require(c._overall_graphics.selectedIndex == preset, "A new effect does not select a different quality preset");
            require(settings.closePanel() && !page.visible && c._overall_graphics.visible &&
                c._select_monitor.visible && !c._texture_q.visible && !settings.getChildByName("_srp_restart_note").visible, "Esc restores the correct controls");
        }

        // A choice that needs another row (SrpNeeds), in English and Croatian (its lines are the longest) at
        // the three UI scales: Reflections (Extra effects) and Motion blur disabled with their
        // saved values while the rows they need do not serve, each explanation naming the need in that row's
        // own texts; 67% TAA dimmed, its hint saying so; each back as soon as a row serves; picking 85% sets
        // Antialiasing to TAA; Cancel and Apply as before, no saved choice changed. Then every language's
        // lines inside the help column and the window. Shots (check.sh's need-*.png): English at UI scale 1
        // and Croatian at 1.5, the main page with Motion blur's hint, then Extra effects on Baked occlusion.
        // check.sh's texts from NEEDS: the line, the five rows' labels, Minimal, Low, Medium, High, FXAA,
        // TAA, the three occlusion levels, then the two lines of a map without baked occlusion.
        private static const NEEDS:int = 123;
        private static const NEED_CASES:Array = [[1, 0], [1.5, 0], [2, 0], [1, 10], [1.5, 10], [2, 10]];
        private static const EFFECT_LABELS:Array = ["Sun contact shadows", "Specular AA", "Baked occlusion", "Wide bloom",
            "Reflections", "Tone mapping"];

        // The Graphics tab with the rows SrpNeeds reads in language `t` and the game's choices, Motion blur
        // High, every effect on, 67% TAA saved; the combined client's texts with the need's line.
        private function needsTab(settings:*, t:Array, aa:int, post:int, ao:int, lighting:int,
            renderer:String = "0"):void
        {
            var root:* = loader.content;
            var quality:Array = [t[NEEDS + 6], t[NEEDS + 7], t[NEEDS + 8], t[NEEDS + 9]];
            var rows:Object = {};
            rows[4] = {label: t[NEEDS + 1], dataProvider: [t[114], "SMAA 1x", t[NEEDS + 10], "SMAA T2x", t[NEEDS + 11]], value: aa};
            rows[12] = {label: t[NEEDS + 4], dataProvider: quality.slice(1), value: lighting};
            rows[15] = {label: t[NEEDS + 2], dataProvider: quality, value: post};
            rows[16] = {label: t[NEEDS + 3], dataProvider: [t[114], t[NEEDS + 12], t[NEEDS + 13], t[NEEDS + 14]], value: ao};
            rows[18] = {label: t[NEEDS + 5], dataProvider: [t[114]].concat(quality.slice(1)), value: 3};
            graphicsTab(settings, renderer, renderer, null, null, rows);
            // the effects' hints, the page's button and way back, Off and On, the timings
            hudTexts(root, t, t.slice(93, 102).concat(t.slice(114, 123), [t[NEEDS]]));
            for (var i:int = 0; i < 5; i++) root.srp_check_option(EFFECTS[i], EFFECT_LABELS[i], "1", "1");
            root.srp_check_option(EFFECTS[5], EFFECT_LABELS[5], "0", "0", "Classic", "Filmic");
            root.srp_check_option(EFFECTS[6], "", "0", "0");
            root.srp_check_option("srp_render_scale", "3D render scale", "4", "4", "100%", "125%", "150%", "85% TAA", "67% TAA");
        }

        private static function needLine(t:Array, label:String, choices:Array):String
        {
            return t[NEEDS].replace("%1$s", label).replace("%2$s", choices.join(" / "));
        }

        // A player's step of a native row to `index`.
        private static function step(row:*, index:int):void
        {
            row.selectedIndex = index;
            row.validateNow();
        }

        private function needsCase(settings:*, t:Array, calls:Array):void
        {
            var root:* = loader.content;
            needsTab(settings, t, 0, 0, 1, 1);
            var c:* = settings.settings_content;
            var blur:* = c._motion_blur;
            var scale:* = c.getChildByName("_srp_render_scale");
            var blurHint:String = t[GRAPHICS_HINT + HINTED.indexOf("_motion_blur")];
            var scaleHint:String = t[GRAPHICS_HINT + HINTED.indexOf("_srp_render_scale")];
            var blurNeed:String = needLine(t, t[NEEDS + 2], [t[NEEDS + 7], t[NEEDS + 8], t[NEEDS + 9]]);
            var scaleNeed:String = needLine(t, t[NEEDS + 1], [t[NEEDS + 11]]);
            var blurOff:Function = function(why:String):void {
                require(!blur.enabled && blur.alpha < 1 && blur.mouseEnabled && blur.selectedIndex == 3 && !blur.prevBtn.enabled
                    && !blur.nextBtn.enabled && blur.tipData.name == blurHint + "\n" + blurNeed,
                    "Motion blur disabled at High, its hint naming its need, " + why + " (" + blur.tipData.name + ")");
            };
            var blurOn:Function = function(why:String):void {
                require(blur.enabled && blur.alpha == 1 && blur.selectedIndex == 3 && blur.prevBtn.enabled && !blur.nextBtn.enabled
                    && blur.tipData.name == blurHint, "Motion blur back at High " + why);
            };
            var scaleOff:Function = function(why:String):void {
                require(scale.visible && scale.alpha < 1 && scale.selectedIndex == 4 && scale.tipData.name == scaleHint + "\n" + scaleNeed,
                    "67% TAA dimmed, its hint naming TAA, " + why + " (alpha " + scale.alpha + ", choice "
                    + scale.selectedIndex + ", antialiasing " + c._antialias.selectedIndex + ": " + scale.tipData.name + ")");
            };
            blurOff("at Minimal post process without TAA");
            scaleOff("without TAA");
            step(c._post_process, 1);
            blurOn("at Low post process");
            step(c._post_process, 0);
            blurOff("at Minimal again");
            // patch 422's list: Off, SMAA 1x, FXAA, SMAA T2x, TAA
            step(c._antialias, 1);
            blurOff("with SMAA 1x");
            scaleOff("with SMAA 1x");
            step(c._antialias, 3);
            blurOn("with SMAA T2x at Minimal");
            scaleOff("with SMAA T2x");
            step(c._antialias, 4);
            blurOn("with TAA at Minimal");
            require(scale.alpha == 1 && scale.tipData.name == scaleHint, "67% TAA in effect with TAA");
            step(c._antialias, 0);
            scaleOff("with antialiasing off again");

            // The effects page: Reflections need their row.
            var button:* = c.getChildByName("_srp_show_effects");
            var page:* = c.getChildByName("_srp_effects_page");
            click(button);
            require(page.visible, "Extra effects opens");
            var need:TextField = page.getChildByName("_srp_effect_need");
            var cost:TextField = page.getChildByName("_srp_effect_cost");
            var timing:TextField = page.getChildByName("_srp_effect_timing");
            var detail:TextField = page.getChildByName("_srp_effect_detail");
            var reflections:* = page.getChildByName("srp_smooth_reflections_row");
            var lightNeed:String = needLine(t, t[NEEDS + 4], [t[NEEDS + 9]]);
            var off:Function = function(row:*, line:String, why:String):void {
                require(row.visible && !row.picker.enabled && row.picker.alpha < 1 && row.picker.selectedIndex == 1 && row.need == line,
                    row.name + " disabled at On " + why);
                row.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                require(need.visible && need.text == line && near(need.x, detail.x) && need.y >= cost.y + cost.height
                    && need.textWidth <= need.width && need.textHeight <= need.height
                    && need.y + need.height <= timing.y - 4, row.name + ": its need under its cost, above the timing ("
                    + need.text + " at " + need.y + ".." + (need.y + need.height) + ", timing " + timing.y + ")");
            };
            var on:Function = function(row:*, why:String):void {
                require(row.picker.enabled && row.picker.alpha == 1 && row.picker.selectedIndex == 1 && row.need == null, row.name + " back " + why);
                row.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                require(!need.visible, row.name + ": no need shown " + why);
            };
            off(reflections, lightNeed, "at Medium lighting");
            reflections.getChildByName("srp_smooth_reflections_quick").dispatchEvent(new MouseEvent(MouseEvent.CLICK, true));
            require(reflections.picker.selectedIndex == 1 && !settings.btn_accept.enabled, "A disabled effect ignores a press");
            page.getChildByName("srp_sun_contact_row").dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
            require(!need.visible, "An effect without a need shows none");
            click(button);
            step(c._lighting_q, 2);
            click(button);
            on(reflections, "at High lighting");
            click(button);
            step(c._lighting_q, 0);
            click(button);
            off(reflections, lightNeed, "at Low lighting");
            click(button);
            require(!page.visible && blur.visible, "Back to quality");

            // Baked occlusion needs Ambient occlusion; the map's own reason comes before that.
            var baked:* = page.getChildByName("srp_baked_ao_row");
            var bakedNeed:String = needLine(t, t[NEEDS + 3], [t[NEEDS + 12], t[NEEDS + 13], t[NEEDS + 14]]);
            step(c._ao_q, 0);
            click(button);
            off(baked, bakedNeed, "with Ambient occlusion Off");
            for each (var without:String in [t[NEEDS + 15], t[NEEDS + 16]])
            {
                root.srp_check_option("srp_baked_ao", t[107], "1", "1", without);
                off(baked, without, "on a map without it");
            }
            root.srp_check_option("srp_baked_ao", t[107], "1", "1");
            off(baked, bakedNeed, "with Ambient occlusion Off again");
            click(button);
            step(c._ao_q, 1);
            click(button);
            on(baked, "with Ambient occlusion");
            click(button);

            // 85% picked without TAA sets TAA, which Cancel takes back with it.
            step(c._lighting_q, 1);
            pick(scale, 3);
            require(c._antialias.selectedIndex == 4 && scale.alpha == 1 && scale.tipData.name == scaleHint
                && settings.btn_accept.enabled, "85% TAA sets Antialiasing to TAA, a change for Apply");
            blurOn("once 85% set TAA");
            click(settings.btn_cancel);
            root.set_values(2, [{id: 4, value: 0}, {id: 15, value: 0}, {id: 16, value: 1}, {id: 12, value: 1}]);
            require(scale.selectedIndex == 4, "Cancel keeps the saved 67%");
            scaleOff("after Cancel");
            blurOff("after Cancel");
            pick(scale, 0);
            require(c._antialias.selectedIndex == 0 && scale.alpha == 1 && scale.tipData.name == scaleHint, "100% needs nothing");
            click(settings.btn_cancel);
            // A change of a needed row: Apply saves it, the effects keep their saved On.
            step(c._ao_q, 0);
            click(settings.btn_accept);
            require(calls.length == 0, "No saved effect or scale changed: " + calls);
        }

        // The window's scale before checkNeeds.
        private var needScale:Array;

        private function checkNeeds(settings:*, step:int, done:Function):void
        {
            var api:Object = loader.contentLoaderInfo.applicationDomain.getDefinition("SrpExe");
            var calls:Array = [];
            api.standIn = function(name:String, value:String):void {
                if (value != null && name != "srp_hud_texts") calls.push(name + "=" + value);
            };
            if (step == 0) needScale = [settings.scaleX, settings.scaleY];
            try
            {
                if (step == NEED_CASES.length)
                {
                    settings.scaleX = settings.scaleY = 1;
                    checkNeedTips(settings, 0, function():void {
                        api.standIn = null;
                        settings.scaleX = needScale[0];
                        settings.scaleY = needScale[1];
                        trace("DISPLAY HINTS needs pass: 5 needs in both states, 2 languages, 3 scales; lines in "
                            + texts.length + " languages");
                        done();
                    });
                    return;
                }
                var language:int = NEED_CASES[step][1];
                var t:Array = texts[language];
                settings.scaleX = settings.scaleY = NEED_CASES[step][0];
                needsCase(settings, t, calls);
                trace("DISPLAY HINTS needs " + t[NEEDS] + " at UI scale " + NEED_CASES[step][0] + " pass");
            }
            catch (error:Error)
            {
                trace("DISPLAY HINTS fail: " + error.getStackTrace());
                return;
            }
            if (step != 0 && step != 4)
            {
                checkNeeds(settings, step + 1, done);
                return;
            }
            // The shots: the main page with Motion blur's hint, then Extra effects on Baked occlusion.
            var c:* = settings.settings_content;
            var shot:String = language == 0 ? "en" : "hr";
            c._motion_blur.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER, true));
            setTimeout(function():void {
                trace("DISPLAY HINTS NEED SHOT main-" + shot);
                setTimeout(function():void {
                    c._motion_blur.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
                    var button:* = c.getChildByName("_srp_show_effects");
                    click(button);
                    c.getChildByName("_srp_effects_page").getChildByName("srp_baked_ao_row")
                        .dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                    trace("DISPLAY HINTS NEED SHOT page-" + shot);
                    setTimeout(function():void {
                        click(button);
                        checkNeeds(settings, step + 1, done);
                    }, 1500);
                }, 1500);
            }, 600);
        }

        // Each language: Motion blur's and 67% TAA's hints with their needs shown inside the window, and
        // Reflections' line inside the help column (needsCase's checks at UI scale 1).
        private function checkNeedTips(settings:*, language:int, done:Function):void
        {
            if (language == texts.length)
            {
                done();
                return;
            }
            try
            {
                var root:* = loader.content;
                var t:Array = texts[language];
                needsTab(settings, t, 0, 0, 1, 1);
                var c:* = settings.settings_content;
                var button:* = c.getChildByName("_srp_show_effects");
                var page:* = c.getChildByName("_srp_effects_page");
                click(button);
                var need:TextField = page.getChildByName("_srp_effect_need");
                var timing:TextField = page.getChildByName("_srp_effect_timing");
                var name:String = "srp_smooth_reflections";
                {
                    page.getChildByName(name + "_row").dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                    require(need.visible && need.textWidth <= need.width && need.y + need.height <= timing.y - 4,
                        name + "'s need inside the help column in language " + language + ": " + need.text);
                }
                // Baked occlusion's three lines: its need, a map without it, a damaged one.
                for each (var line:String in [null, t[NEEDS + 15], t[NEEDS + 16]])
                {
                    if (line != null) root.srp_check_option("srp_baked_ao", t[107], "1", "1", line);
                    else step(c._ao_q, 0);
                    page.getChildByName("srp_baked_ao_row").dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
                    require(need.visible && need.textWidth <= need.width && need.y + need.height <= timing.y - 4,
                        "Baked occlusion's line inside the help column in language " + language + " (" + need.y + ".."
                        + (need.y + need.height) + ", timing " + timing.y + "): " + need.text);
                }
                click(button);
                var picker:* = c._ao_q;
                for (var i:int = 0; i < picker.dataProvider.length; i++)
                {
                    step(picker, i);
                    require(picker.textField.textWidth <= picker.textField.width - 3 && picker.textField2.textWidth <= picker.textField2.width - 3,
                        "Ambient occlusion's label and choice fit in language " + language + ": " + picker.textField.text + " "
                        + picker.textField.textWidth + "/" + picker.textField.width + ", " + picker.textField2.text + " "
                        + picker.textField2.textWidth + "/" + picker.textField2.width);
                }
                needsTab(settings, t, 0, 0, 1, 1);
            }
            catch (error:Error)
            {
                trace("DISPLAY HINTS fail: " + error.getStackTrace());
                return;
            }
            var controls:Array = [c._motion_blur, c.getChildByName("_srp_render_scale")];
            var next:Function = function(i:int):void {
                if (i == controls.length)
                {
                    checkNeedTips(settings, language + 1, done);
                    return;
                }
                var control:* = controls[i];
                control.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER, true));
                setTimeout(function():void {
                    try
                    {
                        var tip:* = tipOf(stage);
                        require(tip && tip.data.name == control.tipData.name && tip.data.name.split("\n").length == 4,
                            control.name + " shows its hint with its need in language " + language);
                        var bounds:Rectangle = tip.getBounds(stage);
                        require(bounds.left >= 0 && bounds.top >= 0 && bounds.right <= stage.stageWidth
                            && bounds.bottom <= stage.stageHeight, control.name + "'s hint inside the window (" + bounds + ")");
                        control.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
                        next(i + 1);
                    }
                    catch (error:Error) { trace("DISPLAY HINTS fail: " + error.getStackTrace()); }
                }, 400);
            };
            next(0);
        }

        // The layout can be tested independently of the optional effects.
        // On the combined build we feed the actual translations and timing.
        private function checkEffectsPage(settings:*):void
        {
            var root:* = loader.content;
            var originalX:Number = settings.scaleX;
            var originalY:Number = settings.scaleY;
            for each (var scale:Number in [1, 1.5, 2])
            {
                settings.scaleX = settings.scaleY = scale;
                for (var i:int = 0; i < texts.length; i++)
                {
                    var t:Array = texts[i];
                    graphicsTab(settings, String(i % 2), String(i % 2));
                    var c:* = settings.settings_content;
                    require(!c.getChildByName("_srp_show_effects").visible, "Ordinary client has no empty page");
                    var hints:Array = t.slice(93,100);
                    var labels:Array = t.slice(105,114);
                    var nav:Array = t.slice(100,102);
                    var choices:Array = t.slice(114,116);
                    var notices:Array = t.slice(116,123);
                    hudTexts(root, t, hints.concat(nav, choices, notices));
                    for each (var hdr:Boolean in [false, true])
                    {
                        exercisePage(settings, labels, hints, choices, notices, hdr);
                    }
                }
            }
            settings.scaleX = originalX;
            settings.scaleY = originalY;
            trace("DISPLAY HINTS effects page pass, SDR and HDR at three scales in " + texts.length + " languages");
        }

        // "Reduce input lag" with each renderer (the Renderer list's DirectX 11, then Vulkan): a checkbox row of the
        // right column under Performance readout, from the exe's answer, enabled, at Performance readout's x (its
        // box and text), a checkbox row's step under it (Fullscreen's to Vertical sync's), above the window's
        // bottom; not in the Vulkan options' panel (which keeps Tear-free); a toggle pending until Apply, Cancel
        // putting the saved state back, the exe's answer kept; then every language's label on one line inside the
        // right column.
        private function checkLowLatency():void
        {
            var root:* = loader.content;
            var settings:* = root.settings_window;
            var c:*;
            var box:*;
            for each (var renderer:String in ["0", "1"])
            {
                graphicsTab(settings, renderer);
                c = settings.settings_content;
                box = c.getChildByName("_" + LOW_LATENCY);
                var perf:* = c.getChildByName("_srp_perf_readout");
                var api:String = renderer == "1" ? "Vulkan" : "DirectX 11";
                require(box != null && box.visible && box.enabled && box.alpha == 1 && box.label == texts[0][LOW_LATENCY_LABEL]
                    && !box.selected && !settings.btn_accept.enabled,
                    "Reduce input lag with " + api + ": a row of the tab with the exe's label, enabled, off, nothing pending");
                box.validateNow();
                perf.validateNow();
                require(perf.visible && near(box.x, perf.x) && near(box.textField.x, perf.textField.x)
                    && near(box.y - perf.y, c._vsync.y - c._fullscreen.y),
                    "Reduce input lag: under Performance readout at its x, a checkbox row's step (" + box.x + "," + box.y
                    + ", the readout " + perf.x + "," + perf.y + ")");
                var bottom:Number = c.bottomContainer.getBounds(c).bottom;
                checkOcclusion(c);
                var column:Array = [c._distance_detail, c.getChildByName("_srp_occlusion"), c.getChildByName("_srp_render_scale"), perf, box];
                for (var i:int = 0; i < column.length; ++i)
                {
                    var next:Number = i + 1 < column.length ? span(column[i + 1])[0] : bottom;
                    require(span(column[i])[1] <= next + 1, "Reduce input lag: " + column[i].name + " (" + span(column[i])
                        + ") over the next (" + next + ")");
                }
                if (renderer == "1")
                {
                    click(c.getChildByName("_srp_vulkan"));
                    var open:* = named(stage, "_srp_vulkan_panel");
                    require(open != null, "Reduce input lag: the Vulkan options open with Vulkan picked");
                    var body:* = open.getChildAt(open.numChildren - 1);
                    require(body.getChildByName("_" + LOW_LATENCY) == null && body.getChildByName("_srp_dxvk_tear_free") != null,
                        "Reduce input lag: not in the Vulkan options' panel, Tear-free still there");
                    settings.closePanel();
                }
                box.selected = true;
                require(settings.btn_accept.enabled, "Reduce input lag: checked is a change");
                click(settings.btn_cancel);
                require(!box.selected && !settings.btn_accept.enabled, "Reduce input lag: Cancel unchecks it");
                box.selected = true;
                click(settings.btn_accept);
                require(box.selected && !settings.btn_accept.enabled, "Reduce input lag: Apply keeps it checked");
                root.srp_check_option(LOW_LATENCY, texts[0][LOW_LATENCY_LABEL], "1", renderer == "1" ? "0" : "1");
                require(box.selected && !settings.btn_accept.enabled, "Reduce input lag: the exe's answer keeps it");
                root.srp_check_option(LOW_LATENCY, texts[0][LOW_LATENCY_LABEL], "0", "0");
                require(!box.selected && !settings.btn_accept.enabled, "Reduce input lag: the exe's answer off unchecks it");
                trace("DISPLAY HINTS low latency with " + api + ": at " + box.x + "," + box.y + " under Performance readout "
                    + perf.y + ", the window's bottom " + bottom);
            }
            var right:Number = c._motion_blur.x + c._motion_blur.width;
            var widest:Number = 0;
            for each (var t:Array in texts)
            {
                root.srp_check_option(LOW_LATENCY, t[LOW_LATENCY_LABEL], "0", "0");
                box.validateNow();
                var end:Number = box.x + box.textField.x + box.textField.textWidth + 4;
                require(box.textField.numLines == 1 && end <= right, "Reduce input lag: " + t[LOW_LATENCY_LABEL]
                    + " on one line inside the right column (to " + end + " of " + right + ")");
                widest = Math.max(widest, end);
            }
            root.srp_check_option(LOW_LATENCY, texts[0][LOW_LATENCY_LABEL], "0", "0");
            trace("DISPLAY HINTS low latency pass: both renderers, the widest label to " + widest + " of " + right);
        }

        // Hover each hinted Graphics control in each language: Borderless (with Fullscreen off in every other
        // language), Vertical sync, Reduce input lag (DirectX 11 in every other language, Vulkan in the rest), then
        // HINTED.
        private function checkDisplayHint(index:int):void
        {
            var per:int = 3 + HINTED.length;
            if (index == texts.length * per)
            {
                trace("DISPLAY HINTS pass: " + per + " Graphics controls in " + texts.length + " languages");
                return;
            }
            try
            {
                var root:* = loader.content;
                var settings:* = root.settings_window;
                var language:int = int(index / per);
                var row:int = index % per;
                var borderless:Boolean = row == 0;
                var t:Array = texts[language];
                if (borderless)
                {
                    needsTab(settings, t, 4, 3, 1, 2, String(language % 2));
                    occlusionAnswer(t, language % 2);
                    settings.settings_content._fullscreen.selected = language % 2 == 0;
                }
                var content:* = settings.settings_content;
                var box:* = row == 0 ? content.getChildByName("_srp_borderless") : row == 1 ? content._vsync
                    : row == 2 ? content.getChildByName("_" + LOW_LATENCY) : content.getChildByName(HINTED[row - 3]);
                var text:String = t[row == 0 ? 57 : row == 1 ? 58 : row == 2 ? LOW_LATENCY_HINT : GRAPHICS_HINT + row - 3];
                require(box != null, (row < 3 ? "a checkbox" : HINTED[row - 3]) + " is on the tab");
                require(box.visible && box.mouseEnabled, box.name + " must receive hover");
                if (row == 2) require(box.enabled, box.name + " enabled with " + (language % 2 ? "Vulkan" : "DirectX 11"));
                if (borderless) require(box.enabled == settings.settings_content._fullscreen.selected, "Fullscreen controls Borderless");
                require(box.tipData && box.tipData.name == text, box.name + " has its translated text");
                if (borderless)
                {
                    var limit:* = content.getChildByName("_srp_frame_limit");
                    require(limit.tipData.name == t[30] && t[30].indexOf("\n+ ") > 0 && t[30].indexOf("\n- ") > 0,
                        "frame rate limit explains benefit and cost");
                }
                // The two rows whose choices are names explain each one on a line of its own, the rest a benefit and a cost.
                var choices:Array = box == content._antialias ? [t[114], "SMAA 1x", t[NEEDS + 10], "SMAA T2x", t[NEEDS + 11]]
                    : box == content._ao_q ? [t[NEEDS + 12], t[NEEDS + 13], t[NEEDS + 14]] : null;
                if (choices == null)
                {
                    require(text.indexOf("\n+ ") > 0 && text.indexOf("\n- ") > 0,
                        box.name + " explains both the benefit and the cost");
                }
                for each (var choice:String in choices)
                {
                    require(text.indexOf("\n" + choice + ":") > 0 || text.indexOf("\n" + choice + " (") > 0,
                        box.name + " explains " + choice + " in language " + language);
                }
                box.validateNow();
                box.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER, true));
                setTimeout(function():void {
                    try
                    {
                        var tip:* = tipOf(stage);
                        require(tip && tip.data.name == text, box.name + " shows its localized hint (" + index + ", shown: " + (tip ? tip.data.name : "none") + ")");
                        var bounds:Rectangle = tip.getBounds(stage);
                        require(bounds.left >= 0 && bounds.top >= 0 && bounds.right <= stage.stageWidth && bounds.bottom <= stage.stageHeight,
                            box.name + "'s hint inside the window (" + bounds + ", language " + language + ")");
                        // a move onto another part of the same control keeps the tip
                        box.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER, true));
                        require(tipOf(stage), box.name + " keeps its hint while the pointer stays on it");
                        // the screenshots: English and Russian
                        var shot:Boolean = (language == 0 || language == 2)
                            && (choices != null || box.name == "_srp_render_scale");
                        if (shot) trace("DISPLAY HINTS SHOT " + box.name.substr(1) + (language == 2 ? "-ru" : ""));
                        setTimeout(function():void {
                            try
                            {
                                box.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
                                require(!tipOf(stage), box.name + " dismisses its hint");
                                checkDisplayHint(index + 1);
                            }
                            catch (error:Error) { trace("DISPLAY HINTS fail: " + error.getStackTrace()); }
                        }, shot ? 2000 : 0);
                    }
                    catch (error:Error) { trace("DISPLAY HINTS fail: " + error.getStackTrace()); }
                }, 400);
            }
            catch (error:Error) { trace("DISPLAY HINTS fail: " + error.getStackTrace()); }
        }

        // root.srp_hud_texts as patch 83 answers it (its TEXTS), in the first dictionary.
        private function hudTexts(root:*, row:Array = null, extra:Array = null):void
        {
            var t:Array = row || texts[0];
            root.srp_hud_texts.apply(null, [t[2], t[5], t[6], t[7], t[8], t[9], t[15], t[16], t[4], t[19],
                t[30], t[31], t[32], t[33], t[34], t[51], t[52], t[53], t[54], t[55], t[56], t[57], t[58]]
                .concat(t.slice(GRAPHICS_HINT, GRAPHICS_HINT + HINTED.length), extra || []));
        }

        // The Vulkan options as patch 83 names them, in the panel's order, and their values without a user.cfg
        // line (Prefer the dedicated GPU on).
        private static const VULKAN:Array = ["srp_dxvk_frame_limit", "srp_dxvk_overlay", "srp_dxvk_low_latency",
            "srp_dxvk_tear_free", "srp_dxvk_dedicated_gpu"];
        private static const VULKAN_DEFAULTS:Array = ["0", "0", "0", "0", "1"];

        // A Vulkan option's answer as patch 83 gives it: name, label, saved, running[, the list's choices].
        private function vulkanAnswer(i:int, saved:String, running:String, row:Array = null):void
        {
            var t:Array = row != null ? row : texts[0];
            var root:* = loader.content;
            if (i == 0) root.srp_check_option(VULKAN[0], t[20], saved, running, t[21], "60", "120", "144", "165", "240");
            else if (i == 1) root.srp_check_option(VULKAN[1], t[25], saved, running, t[21], t[26], t[27], t[28]);
            else root.srp_check_option(VULKAN[i], t[20 + i], saved, running);
        }

        // The Graphics tab as the exe makes it: its 20 options (English labels, values as a game's), then
        // the Renderer list's answers (`saved`: "1" Vulkan) and the Vulkan options' (saved and running).
        // `rows`: index -> {label, dataProvider, value} of rows a check gives its own.
        private function graphicsTab(settings:*, saved:String, running:String = "0", options:Array = null,
            runningOptions:Array = null, rows:Object = null):void
        {
            var root:* = loader.content;
            var labels:Array = ["Monitor", "Resolution", "Fullscreen", "Vertical sync", "Antialiasing", "Texture filtering",
                "Gamma:", "Field of view", "Overall", "Textures", "Geometry", "Shadows", "Lighting", "Water", "Decorations",
                "Post process", "Ambient occlusion", "Particles", "Motion blur", "Distance detail"];
            var list:Array = [], values:Array = [];
            for (var i:int = 0; i < labels.length; ++i)
            {
                var option:Object = {label: labels[i], setter: function(value:*):* { return value; }};
                if (i == 0) option.dataProvider = ["Generic PnP Monitor"];
                else if (i == 1) option.dataProvider = ["1920x1080", "1280x720"];
                else if (i == 4) option.dataProvider = ["Off", "2x", "4x"];
                else if (i == 5) option.dataProvider = ["Bilinear", "Trilinear", "Anisotropic"];
                else if (i != 2 && i != 3 && i != 6 && i != 7) option.dataProvider = ["Low", "Medium", "High"];
                var own:Object = rows != null ? rows[i] : null;
                if (own != null)
                {
                    option.label = own.label;
                    option.dataProvider = own.dataProvider;
                }
                list.push(option);
                values.push({id: i, value: own != null ? own.value : i < 2 || i == 3 ? 0 : i == 2 ? 1 : i == 6 || i == 7 ? 0 : 2});
            }
            try
            {
                settings.selectIndex(2);
            }
            catch (error:Error)
            {
                // the tab's change calls the exe, which a test player lacks
            }
            settings.settings_content.gotoAndStop(3);
            root.set_settings(2, list);
            root.set_values(2, values);
            hudTexts(root);
            root.srp_check_option("srp_dxvk", texts[0][14], saved, running);
            root.srp_check_option("srp_borderless", texts[0][59], "0", "0");
            root.srp_check_option("srp_render_scale", "3D render scale", "0", "0", "100%", "125%", "150%", "85% TAA", "67% TAA");
            occlusionAnswer(texts[0], 0);
            root.srp_check_option(PERF, texts[0][PERF_LABEL], "0");
            for (var o:int = 0; o < VULKAN.length; ++o)
            {
                vulkanAnswer(o, (options || VULKAN_DEFAULTS)[o], (runningOptions || options || VULKAN_DEFAULTS)[o]);
            }
            // the gamma slider's label, which the game sets through the timeline's alias (its FLA text otherwise)
            settings.settings_content.slider_gamma.textField.text = "Gamma:";
        }

        // The Graphics tab's "Performance readout" (patch 285): shown on the tab once answered, a quality row's
        // step under the right column's last row (the distance detail) at its left edge; every dictionary's
        // label inside the column, its box and label above the window's bottom; a toggle pending until Apply,
        // Cancel putting it back, the exe's answer kept.
        private function checkPerfReadout(settings:*, content:MovieClip):void
        {
            try
            {
                var box:* = content.getChildByName("_" + PERF);
                var last:* = content.getChildByName("_srp_occlusion");
                require(box != null && box.visible && box.alpha == 1 && box.label == texts[0][PERF_LABEL] && !box.selected,
                    PERF + ": shown on the Graphics tab with the exe's label, off");
                var step:Number = content._motion_blur.y - content._particples_q.y;
                var scale:* = content.getChildByName("_srp_render_scale");
                require(scale != null && scale.visible && scale.selectedIndex == 0 && scale.dataProvider.length == 5
                    && scale.dataProvider[3] == "85% TAA" && scale.dataProvider[4] == "67% TAA",
                    "3D render scale keeps the three existing choices and offers 85% and 67% with TAA");
                require(last != null && near(scale.x, last.x) && near(scale.y, last.y + step)
                    && near(box.x, last.x) && near(box.y, scale.y + scale.height),
                    PERF + ": a row's step under the last quality row (" + box.x + "," + box.y + ")");
                var right:Number = content._motion_blur.x + content._motion_blur.width;
                var bottom:Number = content.bottomContainer.getBounds(content).bottom;
                require(span(box)[1] <= bottom, PERF + ": above the window's bottom (" + bottom + "): " + span(box)[1]);
                for each (var row:Array in texts)
                {
                    var was:String = box.label;
                    box.label = row[PERF_LABEL];
                    box.validateNow();
                    var end:Number = box.x + box.textField.x + box.textField.textWidth;
                    var labelBottom:Number = box.y + box.textField.y + box.textField.textHeight;
                    box.label = was;
                    box.validateNow();
                    require(end < right && labelBottom <= bottom, PERF + ": " + row[PERF_LABEL] + " in the column (" + end + " of "
                        + right + "), above the window's bottom (" + labelBottom + " of " + bottom + ")");
                }
                box.selected = true;
                box.dispatchEvent(new Event(Event.SELECT));
                require(box.selected && settings.btn_accept.enabled, PERF + ": a toggle is a change (Apply enabled)");
                click(settings.btn_cancel);
                require(!box.selected && !settings.btn_accept.enabled, PERF + ": Cancel puts the saved state (off) back");
                var root:* = loader.content;
                root.srp_check_option(PERF, texts[0][PERF_LABEL], "1");
                require(box.selected && !settings.btn_accept.enabled, PERF + ": the exe's answer (on) shown, nothing pending");
                root.srp_check_option(PERF, texts[0][PERF_LABEL], "0");
                trace("SETTINGS performance readout: at " + box.x + "," + box.y + ", every dictionary's label in the column, Apply and Cancel");
            }
            catch (error:Error)
            {
                trace("SETTINGS RESULT fail: " + error.message);
            }
        }

        // The Graphics tab's Renderer list (patch 83's srp_dxvk, docs/notes/dxvk-option.md): shown there
        // only, once the exe answers, built as Monitor's (its label on its left, the same size), one of
        // Monitor's steps under it, the Vulkan options' row a step under that; the rows under them two steps
        // down, in order without overlaps, no field of view (the Gameplay tab's), the preset
        // buttons side by side inside their panel, as on main; every dictionary's label and choices
        // inside the list's fields; a pick pending until Apply, Cancel dropping it; the restart note beside
        // Apply while a saved value is not the running one. Ends back on the gameplay tab.

        // The open list of the stage (a dropdown's OptionScrollingList, PopUpManager's), or null.
        private function openList(at:DisplayObjectContainer):DisplayObject
        {
            for (var i:int = 0; i < at.numChildren; ++i)
            {
                var child:DisplayObject = at.getChildAt(i);
                if (child.visible && getQualifiedClassName(child).indexOf("OptionScrollingList") >= 0) return child;
                var inner:DisplayObjectContainer = child as DisplayObjectContainer;
                var found:DisplayObject = inner != null ? openList(inner) : null;
                if (found != null) return found;
            }
            return null;
        }

        // The restart note: Settings' own "Applies after restart." (patch 83's text in root.srp_hud_texts), a child
        // of the window under Apply, in its bottom panel left of Apply (a gap off the panel's edge and off Apply),
        // centred on the buttons' row, under the tab's content; every dictionary's text inside that room, in two
        // lines at most, cut by nothing. Ends with the first dictionary's texts.
        private function checkRestartNote(settings:*, when:String):void
        {
            var root:* = loader.content;
            var note:TextField = settings.getChildByName("_srp_restart_note") as TextField;
            require(note != null && note.visible && settings.getChildIndex(note) < settings.getChildIndex(settings.btn_accept),
                when + ": the restart note shown, the window's, under Apply");
            var accept:Rectangle = settings.btn_accept.getBounds(settings);
            var panel:Rectangle = settings.bottomContainer.getBounds(settings);
            var tab:Number = settings.settings_content.bottomContainer.getBounds(settings).bottom;
            var widest:Number = 0, most:int = 0;
            for each (var row:Array in texts)
            {
                hudTexts(root, row);
                var place:String = " (" + note.x + "," + note.y + " " + note.width + "x" + note.height + ", text "
                    + note.textWidth + "x" + note.textHeight + " in " + note.numLines + " lines; panel " + panel + ", Apply "
                    + accept + ", the tab to " + tab + ")";
                require(note.text == row[4] && note.numLines <= 2 && note.textWidth + 4 <= note.width + 0.1
                    && note.textHeight + 4 <= note.height + 0.1, when + ": " + row[4] + " whole in two lines at most" + place);
                require(note.x >= panel.left + 1 && note.x + note.width <= accept.left - 1 && note.y >= Math.max(panel.top, tab)
                    && note.y + note.height <= panel.bottom, when + ": " + row[4] + " in the bottom panel left of Apply, under the tab"
                    + place);
                require(Math.abs(note.y + note.height / 2 - (accept.top + accept.height / 2)) < 0.6,
                    when + ": " + row[4] + " centred on the buttons' row" + place);
                widest = Math.max(widest, note.textWidth);
                most = Math.max(most, note.numLines);
            }
            hudTexts(root);
            trace("SETTINGS restart note " + when + ": at " + note.x + "," + note.y + " " + note.width + " wide left of Apply ("
                + accept.left + "), the widest line " + widest + ", " + most + " lines at most");
        }

        // The restart note for the Renderer: hidden while the saved choice is the running one, shown while Vulkan is
        // saved and DirectX 11 runs (checkRestartNote), the tab's rows where they were either way; hidden again. And
        // the Renderer's list opening at Monitor's box.
        private function checkNote(settings:*, content:MovieClip, list:*, monitor:*):void
        {
            var c:* = content;
            var note:TextField = settings.getChildByName("_srp_restart_note") as TextField;
            var rows:Array = [c._fscr_resolution, c._fullscreen, c._vsync, c._antialias, c._filtering, c.slider_gamma];
            var hidden:Array = rows.map(function(r:*, ...rest):Number { return r.y; });
            require(note != null && !note.visible, "restart note: hidden while the saved choice is the running one");
            graphicsTab(settings, "1", "0");
            require(note.visible && note.text == texts[0][4], "restart note: shown while Vulkan is saved and DirectX 11 runs");
            var shown:Array = rows.map(function(r:*, ...rest):Number { return r.y; });
            require(hidden.join() == shown.join(), "restart note: the rows stay where they are (" + hidden + " / " + shown + ")");
            checkRestartNote(settings, "Graphics");
            // the Renderer's list opens under its box, where Monitor's opens
            var lefts:Array = [];
            for each (var dropdown:* in [monitor, list])
            {
                dropdown.open();
                var open:DisplayObject = openList(content.stage);
                require(open != null, dropdown.name + "'s list opens");
                lefts.push(open.getBounds(content.stage).left);
                dropdown.close();
                require(openList(content.stage) == null, dropdown.name + "'s list closes");
            }
            require(Math.abs(lefts[0] - lefts[1]) < 1, "the Renderer's list opens at Monitor's box (" + lefts + ")");
            graphicsTab(settings, "0", "0");
            require(!note.visible && rows.map(function(r:*, ...rest):Number { return r.y; }).join() == hidden.join(),
                "restart note: hidden again, the rows where they were");
            trace("SETTINGS Graphics: both lists open at x " + lefts);
        }

        private function checkGraphics(settings:*, content:MovieClip, gameplay:Array, gameplayValues:Array):void
        {
            var root:* = loader.content;
            var list:* = content.getChildByName("_srp_renderer");
            require(list != null && !list.visible, "Renderer: not on the gameplay tab");
            var fresh:* = new (Object(content).constructor as Class)();
            fresh.gotoAndStop(3);
            graphicsTab(settings, "0");
            var c:* = content;
            require(c.currentFrame == 3 && list.visible && list.alpha == 1 && list.textFieldLabel.text == texts[0][14]
                && list.selectedIndex == 0 && list.dataProvider.length == 2 && list.dataProvider[0] == texts[0][15]
                && list.dataProvider[1] == texts[0][16] && !settings.btn_accept.enabled,
                "Renderer: on the Graphics tab, the exe's label and choices, DirectX 11, nothing pending");
            var step:Number = fresh._fscr_resolution.y - fresh._select_monitor.y;
            var monitor:* = c._select_monitor;
            require(near(list.x, monitor.x) && near(list.y, monitor.y + step) && Math.abs(list.width - monitor.width) < 1
                && Math.abs(list.height - monitor.height) < 1, "Renderer: Monitor's size, one of its steps under it ("
                + list.width + "x" + list.height + " at " + list.y + ")");
            // the rows under it down two steps (the Renderer's and the Vulkan options' rows); Antialiasing, Texture
            // filtering and gamma from the frame rate limit's row under Vertical sync (in order: the column's check below)
            for each (var moved:String in ["_fscr_resolution", "_fullscreen", "_vsync"])
            {
                require(near(c[moved].y, fresh[moved].y + 2 * step), "Renderer: " + moved + " two steps down");
            }
            checkNote(settings, content, list, monitor);
            var column:Array = [c._select_monitor, list, c.getChildByName("_srp_vulkan"), c._fscr_resolution, c._fullscreen, c._vsync, c._antialias, c._filtering,
                c.slider_gamma];
            // the field of view is the Gameplay tab's: none here, and no control of the tab named for the video
            // options' dead option 7
            var fovHere:* = c.getChildByName("_srp_fov");
            require(c.getChildByName("_slider_fov") == null && (fovHere == null || !fovHere.visible),
                "Graphics: no field of view slider (the Gameplay tab's)");
            var panel:Rectangle = c.bottomContainer.getBounds(content);
            for (var i:int = 0; i < column.length; ++i)
            {
                var here:Array = span(column[i]);
                require(column[i].visible, "Graphics: " + column[i].name + " shown");
                var next:Number = i + 1 < column.length ? span(column[i + 1])[0] : panel.top;
                require(here[1] <= next + 1, "Graphics: " + column[i].name + " (" + here + ") over the next (" + next + ")");
            }
            // the buttons draw at their new width in the next frame: now, for the measure
            c.button_optimal_video.validateNow();
            c.button_default_video.validateNow();
            var optimal:Rectangle = c.button_optimal_video.getBounds(content);
            var standard:Rectangle = c.button_default_video.getBounds(content);
            // the preset panel where it was before the Vulkan options (its top, size and buttons main's)
            require(c.bottomContainer.visible && panel.containsRect(optimal) && panel.containsRect(standard)
                && optimal.right < standard.left && near(optimal.y, standard.y), "Graphics: the preset buttons side by "
                + "side inside their panel (" + optimal + ", " + standard + " in " + panel + ")");
            require(near(panel.bottom, fresh.bottomContainer.getBounds(fresh).bottom)
                && near(panel.top, fresh.bottomContainer.getBounds(fresh).top + 50 + step),
                "Graphics: the panel's top and bottom main's (" + panel + ")");
            var labelEnd:Number = list.x + list.textFieldLabel.x + list.textFieldLabel.width;
            var widestLabel:Number = 0, widestChoice:Number = 0;
            var choices:Object = list.dataProvider;
            for each (var row:Array in texts)
            {
                list.textFieldLabel.text = row[14];
                require(list.textFieldLabel.textWidth + 4 < list.textFieldLabel.width, "Renderer: " + row[14]
                    + " fits its label (" + list.textFieldLabel.textWidth + " of " + list.textFieldLabel.width + ")");
                widestLabel = Math.max(widestLabel, list.textFieldLabel.textWidth);
                list.dataProvider = new (loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.data.DataProvider")
                    as Class)([row[15], row[16]]);
                for (var choice:int = 0; choice < 2; ++choice)
                {
                    list.selectedIndex = choice;
                    list.validateNow();
                    // Monitor's list leaves its field a little room: within half its 2-pixel gutters the
                    // text is drawn whole (the screenshot's "Vulkan/DXVK")
                    require(list.textField.textWidth + 2 < list.textField.width * list.scaleX, "Renderer: " + row[15 + choice]
                        + " fits the list (" + list.textField.textWidth + " of " + list.textField.width * list.scaleX + ")");
                    widestChoice = Math.max(widestChoice, list.textField.textWidth);
                }
            }
            list.textFieldLabel.text = texts[0][14];
            list.dataProvider = choices;
            list.selectedIndex = 0;
            list.validateNow();
            require(!settings.btn_accept.enabled, "Renderer: nothing pending after the texts' check");
            trace("SETTINGS Graphics: Renderer at " + list.y + " under Monitor " + monitor.y + ", gamma to " + span(c.slider_gamma)[1]
                + ", panel " + panel.top + "-" + panel.bottom + "; widest label " + widestLabel + ", widest choice " + widestChoice);
            pick(list, 1);
            require(settings.btn_accept.enabled, "Renderer: picking Vulkan enables Apply");
            click(settings.btn_cancel);
            require(list.selectedIndex == 0 && !settings.btn_accept.enabled, "Renderer: Cancel puts DirectX 11 back");
            pick(list, 1);
            click(settings.btn_accept);
            require(list.selectedIndex == 1 && !settings.btn_accept.enabled, "Renderer: Apply saves Vulkan");
            var note:* = settings.getChildByName("_srp_restart_note");
            require(note.visible, "Renderer: the note after Apply of Vulkan (DirectX 11 running)");
            root.srp_check_option("srp_dxvk", texts[0][14], "1", "0");
            require(list.selectedIndex == 1 && !settings.btn_accept.enabled && note.visible,
                "Renderer: the exe's answer (on, DirectX running) keeps it, the note shown");
            pick(list, 0);
            require(settings.btn_accept.enabled, "Renderer: DirectX 11 over a saved Vulkan is a change");
            click(settings.btn_cancel);
            require(list.selectedIndex == 1, "Renderer: Cancel: Vulkan again");
            root.srp_check_option("srp_dxvk", texts[0][14], "0", "0");
            require(list.selectedIndex == 0 && !settings.btn_accept.enabled && !note.visible,
                "Renderer: the exe's answer sets the saved choice; saved as running, no note");
            root.srp_check_option("srp_dxvk", texts[0][14], "1", "1");
            require(!note.visible, "Renderer: Vulkan saved and running: no note");
            pick(list, 0);
            click(settings.btn_accept);
            require(note.visible, "Renderer: Apply of DirectX 11 while DXVK runs: the note");
            root.srp_check_option("srp_dxvk", texts[0][14], "0", "0");
            graphicsTab(settings, "0");
            require(list.visible && near(list.y, monitor.y + step) && near(c._fscr_resolution.y, fresh._fscr_resolution.y + 2 * step),
                "Renderer: the tab bound again, every row moved once");
            require(!settings.btn_accept.enabled, "Renderer: nothing pending after the checks");
            trace("SETTINGS Graphics: Renderer pass");
            checkVulkan(settings, content, step);
            trace("SETTINGS Graphics: Vulkan options pass");
            try
            {
                settings.selectIndex(0);
            }
            catch (error:Error)
            {
            }
            content.gotoAndStop(1);
            root.set_settings(0, gameplay);
            root.set_values(0, gameplayValues);
            require(!list.visible && !settings.btn_accept.enabled, "Renderer: not on the gameplay tab again, nothing pending");
        }

        // Scaleform centres a CheckBoxMultiline's label on its box (TextFieldEx.setVerticalAlign, VALIGN_CENTER:
        // the game draws it so, the owner's screenshot of 2026-11-05 shows Fullscreen's), Ruffle draws it at its
        // field's top. For the screenshots, each such label moved where the game draws it (`on`), or back.
        private var centred:Dictionary = new Dictionary(true);

        private function centreCheckboxTexts(at:DisplayObjectContainer, on:Boolean):void
        {
            var multiline:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.buttons.CheckBoxMultiline") as Class;
            for (var i:int = 0; i < at.numChildren; ++i)
            {
                var child:DisplayObject = at.getChildAt(i);
                var label:TextField = child as TextField;
                if (label != null && at is multiline)
                {
                    // [its own y, the y given here]: a y not given here is the timeline's anew
                    var was:Array = centred[label];
                    if (was == null || label.y != was[1])
                    {
                        was = [label.y, label.y];
                        centred[label] = was;
                    }
                    label.y = on ? was[0] + Math.max(0, (label.height - label.textHeight - 4) / 2) : was[0];
                    was[1] = label.y;
                }
                else if (child is DisplayObjectContainer)
                {
                    centreCheckboxTexts(DisplayObjectContainer(child), on);
                }
            }
        }

        // Each control of the Vulkan options' panel in the look of the same control in the column (the lists the
        // Renderer list's, the checkboxes Vertical sync's off and Fullscreen's on): the same class, scale, size,
        // alpha, colour, filters and frame, the same parts at the same places, each text in the same format.
        private function checkVulkanLook(settings:*):void
        {
            var c:* = settings.settings_content;
            var renderer:* = c.getChildByName("_srp_renderer");
            var pairs:Array = [
                [renderer, "_srp_dxvk_frame_limit"], [renderer, "_srp_dxvk_overlay"],
                [named(c, "_vsync"), "_srp_dxvk_low_latency"], [named(c, "_vsync"), "_srp_dxvk_tear_free"],
                [named(c, "_fullscreen"), "_srp_dxvk_dedicated_gpu"]];
            for each (var pair:Array in pairs)
            {
                var stock:String = lookOf(pair[0]);
                var ours:String = lookOf(vulkanControl(settings, pair[1]));
                trace("SETTINGS look " + pair[0].name + " at " + pair[0].getBounds(stage) + ", " + pair[1] + " at "
                    + vulkanControl(settings, pair[1]).getBounds(stage));
                require(stock == ours, "Vulkan options: " + pair[1] + " looks unlike " + pair[0].name + ":\n  " + stock + "\n  " + ours);
            }
            trace("SETTINGS Vulkan options: each control in its column twin's look (" + lookOf(renderer).length + ", "
                + lookOf(named(c, "_fullscreen")).length + " characters of look each)");
        }

        // A display object's look, without its place, name and text: its class, scale on the stage, size, alpha
        // and colour on the stage, filters, frame, and its parts' (each at its place in it).
        private function lookOf(at:DisplayObject):String
        {
            function round(n:Number):Number { return Math.round(n * 100) / 100; }
            var look:String = getQualifiedClassName(at) + " scale " + round(at.transform.concatenatedMatrix.a) + ","
                + round(at.transform.concatenatedMatrix.d) + " size " + round(at.width) + "x" + round(at.height)
                + " colour " + at.transform.concatenatedColorTransform + " visible " + at.visible + " filters "
                + at.filters.map(function (f:*, ...rest):String {
                    return getQualifiedClassName(f) + "(" + [f.color, f.alpha, f.blurX, f.blurY, f.strength, f.distance, f.angle] + ")";
                });
            var label:TextField = at as TextField;
            if (label != null)
            {
                var format:TextFormat = label.getTextFormat();
                look += " text " + [format.font, format.size, format.color, format.bold, format.italic, label.embedFonts,
                    label.antiAliasType, label.textColor];
            }
            if (at is MovieClip) look += " frame " + MovieClip(at).currentLabel;
            var parts:DisplayObjectContainer = at as DisplayObjectContainer;
            if (parts != null)
            {
                look += " [";
                for (var i:int = 0; i < parts.numChildren; ++i)
                {
                    var part:DisplayObject = parts.getChildAt(i);
                    look += (i > 0 ? "; " : "") + "at " + round(part.x) + "," + round(part.y) + " " + lookOf(part);
                }
                look += "]";
            }
            return look;
        }

        // The stage's display object of that name (a popup's: PopUpManager's canvas), or null.
        private function named(at:DisplayObjectContainer, name:String):DisplayObject
        {
            for (var i:int = 0; i < at.numChildren; ++i)
            {
                var child:DisplayObject = at.getChildAt(i);
                if (child.name == name) return child;
                var inner:DisplayObjectContainer = child as DisplayObjectContainer;
                var found:DisplayObject = inner != null ? named(inner, name) : null;
                if (found != null) return found;
            }
            return null;
        }

        // The Vulkan options (docs/notes/dxvk-option.md): the button a step under the Renderer list, across
        // its row (the preset buttons' SetingsButton), disabled while the list shows DirectX 11 and enabled by
        // a Vulkan pick before Apply; a press opens the panel right under it, its edges the button's, over the
        // column: the two lists (the exe's choices) and the three checkboxes on one step, in order, each
        // showing its saved value, every dictionary's texts inside; a press in it or on its open list keeps
        // it, one outside, the button again or Esc closes it (the window stays),
        // DirectX 11 picked closes it; a change pending until Apply, Cancel dropping it; the restart note while a
        // saved value is not the running one.
        // A control of the Vulkan options' panel (a popup's: found on the stage once it has been open).
        private function vulkanControl(settings:*, name:String):*
        {
            var panel:* = named(settings.stage, "_srp_vulkan_panel");
            return panel != null ? panel.getChildAt(panel.numChildren - 1).getChildByName(name) : null;
        }

        // The tooltip shown on the stage (a TipRenderer's), or null.
        private function tipOf(at:DisplayObjectContainer):DisplayObject
        {
            for (var i:int = 0; i < at.numChildren; ++i)
            {
                var child:DisplayObject = at.getChildAt(i);
                if (child.visible && getQualifiedClassName(child).indexOf("TipRenderer") >= 0) return child;
            }
            return null;
        }

        private function checkVulkan(settings:*, content:MovieClip, step:Number):void
        {
            var root:* = loader.content;
            var c:* = content;
            var list:* = c.getChildByName("_srp_renderer");
            var row:* = c.getChildByName("_srp_vulkan");
            var note:* = settings.getChildByName("_srp_restart_note");
            graphicsTab(settings, "0");
            row.validateNow();
            var optimal:* = c.button_optimal_video;
            require(row.visible && row.label == texts[0][19] && getQualifiedClassName(row) == getQualifiedClassName(optimal)
                && !row.enabled && !settings.btn_accept.enabled,
                "Vulkan options: the button (" + getQualifiedClassName(row) + ", the preset buttons' " + getQualifiedClassName(optimal)
                + ") with the exe's text, disabled while the Renderer shows DirectX 11, nothing pending");
            optimal.validateNow();
            require(near(row.x, list.x) && row.width >= optimal.width - 0.5 && row.width <= list.width
                && near(row.height, optimal.height) && near(row.y + row.height / 2, list.y + step + list.height / 2),
                "Vulkan options: the button at the column's left edge, the preset buttons' size (" + optimal.width + "x"
                + optimal.height + "), centred on the row one step under the Renderer (" + row.x + "," + row.y + " "
                + row.width + "x" + row.height + ")");
            // the drop-down's arrow at the button's right end, after its text, greyed with it
            var arrow:* = c.getChildByName("_srp_vulkan_arrow");
            // drawn where its mask (its second child) cuts the art: the art's own bounds run on unmasked
            var arrowAt:Rectangle = arrow.getChildAt(1).getBounds(content);
            var buttonAt:Rectangle = row.getBounds(content);
            var textAt:Rectangle = row.textField.getBounds(content);
            require(arrow.visible && arrow.alpha < 1 && arrow.scaleY > 0 && arrowAt.right < buttonAt.right - 2
                && arrowAt.left > buttonAt.left + buttonAt.width / 2 && arrowAt.left >= textAt.left + row.textField.textWidth
                && Math.abs((arrowAt.top + arrowAt.bottom) / 2 - (buttonAt.top + buttonAt.bottom) / 2) < 2,
                "Vulkan options: the arrow pointing down at the button's right end, after its text, greyed with it ("
                + arrowAt + " on " + buttonAt + ", text from " + textAt.left + " " + row.textField.textWidth + " wide, alpha "
                + arrow.alpha + ")");
            click(row);
            require(named(content.stage, "_srp_vulkan_panel") == null, "Vulkan options: a press of the disabled button opens nothing");
            pick(list, 1);
            row.validateNow();
            require(row.enabled && settings.btn_accept.enabled, "Vulkan options: enabled by a Vulkan pick before Apply");
            click(row);
            var panel:* = named(content.stage, "_srp_vulkan_panel");
            require(panel != null && panel.stage != null, "Vulkan options: the button opens the panel");
            require(row.currentLabel == "down" && row.mouseEnabled && arrow.scaleY < 0 && arrow.alpha == 1,
                "Vulkan options: the button held pressed (its down frames), its arrow turned up, while the panel is open (frame "
                + row.currentFrame + ")");
            var body:* = panel.getChildAt(panel.numChildren - 1);
            var controls:Array = VULKAN.map(function(name:String, ...rest):* { return body.getChildByName("_" + name); });
            for each (var control:* in controls) control.validateNow();
            // each option's hint: the game's tooltip (SrvProfileTipRenderer) with the exe's text: a list's one line, a
            // checkbox's three (what it does, "+", "-"), in every dictionary
            for (var h:int = 0; h < controls.length; ++h)
            {
                require(controls[h].tipData != null
                    && controls[h].tipData.name == texts[0][30 + h]
                    && texts.every(function(t:Array, ...rest):Boolean { return t[30 + h].split("\n").length == (h < 2 ? 1 : 3); }),
                    "Vulkan options: " + VULKAN[h] + " has its hint (" + (controls[h].tipData ? controls[h].tipData.name : null) + ")");
            }
            var Point:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("flash.geom.Point") as Class;
            // the panel as drawn: its frame (the tab round the button joined to it: the panel from its own top,
            // the button's bottom), less the half pixel its border adds on each side (a checkbox's empty room
            // may reach further, unseen)
            var bounds:Rectangle = panel.getChildByName("_srp_vulkan_hit").getBounds(content.stage);
            var tabAt:Rectangle = c.getChildByName("_srp_vulkan_frame").getBounds(content.stage);
            // the popup takes presses on its rectangle only; its art lies in the tab, under the button
            require(!panel.mouseEnabled && c.getChildIndex(c.getChildByName("_srp_vulkan_frame")) < c.getChildIndex(row),
                "Vulkan options: the popup takes no press but on its rectangle, its frame under the button");
            bounds.inflate(-0.5, -0.5);
            bounds.top = panel.localToGlobal(new Point(0, 0)).y + 0.5;
            var rowBounds:Rectangle = row.getBounds(content.stage);
            var divider:Number = content.localToGlobal(new Point(c._overall_graphics.x - 20, 0)).x;
            var listBounds:Rectangle = list.getBounds(content.stage);
            require(Math.abs(bounds.top - rowBounds.bottom) < 1 && bounds.left < rowBounds.left && bounds.left < listBounds.left
                && bounds.right > listBounds.right && bounds.right < divider,
                "Vulkan options: the panel flush under the button, a little wider than the column on both sides, over it ("
                + bounds + " under " + rowBounds + ", the column " + listBounds + ", the right column at " + divider + ")");
            // its frame one piece with the button: round it, from the panel's left to past its right, over its top
            require(tabAt.left < rowBounds.left && tabAt.top < rowBounds.top && near(tabAt.left, bounds.left - 0.5),
                "Vulkan options: the panel's frame round the button too (" + tabAt + ", the button " + rowBounds + ")");
            // the frame round the button the same gap off the button's drawn art on the left, the right and the top,
            // as they look: the window drawn, from inside the button's art out, the dark run between the art's
            // last light pixel and the frame's light outer line (the gap and the frame's dark band)
            var window:DisplayObject = settings;
            var picture:BitmapData = new BitmapData(Math.ceil(window.width) + 40, Math.ceil(window.height) + 40, false, 0);
            var shift:Matrix = window.transform.matrix.clone();
            var corner:Rectangle = window.getBounds(window.parent);
            shift.translate(20 - corner.x, 20 - corner.y);
            picture.draw(window, shift);
            var where:Rectangle = row.getBounds(window.parent);
            where.offset(20 - corner.x, 20 - corner.y);
            var light:Function = function(x:int, y:int):Boolean {
                var colour:uint = picture.getPixel(x, y);
                return ((colour >> 16 & 0xFF) + (colour >> 8 & 0xFF) + (colour & 0xFF)) / 3 > 0x40;
            };
            // from (x, y) a step (dx, dy) at a time: into the art's light, through it, then the dark run's length
            var darkRun:Function = function(x:int, y:int, dx:int, dy:int):int {
                while (!light(x, y)) { x += dx; y += dy; }
                while (light(x, y)) { x += dx; y += dy; }
                var run:int = 0;
                while (!light(x, y) && run < 40) { x += dx; y += dy; run++; }
                return run;
            };
            var lowY:int = int(where.bottom - 4);
            var leftGap:int = darkRun(int(where.left + 4), lowY, -1, 0);
            var rightGap:int = darkRun(int(where.right - 4), lowY, 1, 0);
            var topGap:int = darkRun(int(where.left + 4), int(where.top + where.height / 2), 0, -1);
            require(Math.abs(leftGap - rightGap) <= 0.5 && Math.abs(topGap - leftGap) <= 0.5 && leftGap >= 4,
                "Vulkan options: the frame the same gap off the button's drawn art (dark runs to the frame's light line): left "
                + leftGap + ", right " + rightGap + ", top " + topGap);
            trace("SETTINGS Vulkan options: the frame's dark runs round the button (its gap and band): left " + leftGap
                + ", right " + rightGap + ", top " + topGap);
            // the column's grid: each list at the Renderer list's place and width (its label and box at theirs), each
            // checkbox at Fullscreen's x, its text where Fullscreen's is on its box
            var origin:* = content.globalToLocal(body.localToGlobal(new Point(0, 0)));
            for (var g:int = 0; g < controls.length; ++g)
            {
                var gx:Number = origin.x + controls[g].x;
                require(g < 2 ? near(gx, list.x) && near(controls[g].width, list.width) && near(controls[g].textFieldLabel.x,
                        list.textFieldLabel.x)
                    : near(gx, c._fullscreen.x) && near(controls[g].textField.y, c._fullscreen.textField.y)
                        && near(controls[g].textField.x, c._fullscreen.textField.x),
                    "Vulkan options: " + VULKAN[g] + " on the column's grid (x " + gx + ")");
            }
            for each (var underRow:* in [c._fscr_resolution, c._fullscreen, c._vsync, c._antialias, c._filtering,
                c.slider_gamma])
            {
                var rowSpan:Rectangle = underRow.getBounds(content.stage);
                require(!(rowSpan.top < bounds.bottom && rowSpan.bottom > bounds.bottom), "Vulkan options: the panel ("
                    + bounds + ") ends on a row's boundary, " + underRow.name + " (" + rowSpan + ") not half under it");
            }
            var labels:Array = [texts[0][20], texts[0][25], texts[0][22], texts[0][23], texts[0][24]];
            var at:Number = -1;
            for (var i:int = 0; i < controls.length; ++i)
            {
                var one:* = controls[i];
                var label:String = i < 2 ? one.textFieldLabel.text : one.label;
                require(one != null && one.visible && one.alpha == 1 && label == labels[i], "Vulkan options: " + VULKAN[i]
                    + " in the panel with the exe's label (" + label + ")");
                var top:Number = span(one)[0];
                require(top > at && near(one.x, controls[0].x), "Vulkan options: " + VULKAN[i] + " in order, at the panel's left");
                at = span(one)[1];
                require(at <= panel.height, "Vulkan options: " + VULKAN[i] + " inside the panel (" + at + " of " + panel.height + ")");
            }
            require(controls[0].dataProvider.length == 6 && controls[0].dataProvider[0] == texts[0][21]
                && controls[0].dataProvider[3] == "144" && controls[1].dataProvider.length == 4
                && controls[1].dataProvider[2] == texts[0][27] && controls[0].selectedIndex == 0 && controls[1].selectedIndex == 0
                && !controls[2].selected && !controls[3].selected && controls[4].selected,
                "Vulkan options: the lists' choices; each control its saved value (Prefer the dedicated GPU on)");
            var rhythm:Number = controls[1].y - controls[0].y;
            for (i = 1; i < controls.length; ++i)
            {
                require(near(controls[i].y - controls[i - 1].y, rhythm), "Vulkan options: the five rows on one step ("
                    + VULKAN[i] + ": " + (controls[i].y - controls[i - 1].y) + ", " + rhythm + ")");
            }
            // the background as drawn (its 1-pixel border adds half a pixel on each side)
            var under:Number = bounds.height - (controls[4].y + 26);
            require(rhythm >= step - 0.1 && rhythm <= step + 3 && Math.abs(controls[0].width - list.width) < 1
                && Math.abs(under - controls[0].y) < 1.5,
                "Vulkan options: the rows a list's step apart (or a little more, to end on a row's edge), the lists the "
                + "Renderer's width, the padding over the first row the padding under the last (" + controls[0].y + ", "
                + under + "; step " + rhythm + ")");
            // every dictionary's texts inside the panel
            var widest:Number = 0;
            var DataProvider:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.data.DataProvider") as Class;
            for each (var t:Array in texts)
            {
                vulkanAnswer(0, "0", "0", t);
                vulkanAnswer(1, "0", "0", t);
                for (i = 2; i < controls.length; ++i) vulkanAnswer(i, VULKAN_DEFAULTS[i], VULKAN_DEFAULTS[i], t);
                for (i = 0; i < 2; ++i)
                {
                    var menu:* = controls[i];
                    require(menu.textFieldLabel.textWidth + 4 < menu.textFieldLabel.width, "Vulkan options: " + menu.textFieldLabel.text
                        + " fits its label (" + menu.textFieldLabel.textWidth + " of " + menu.textFieldLabel.width + ")");
                    for (var choice:int = 0; choice < menu.dataProvider.length; ++choice)
                    {
                        menu.selectedIndex = choice;
                        menu.validateNow();
                        require(menu.textField.textWidth + 2 < menu.textField.width * menu.scaleX, "Vulkan options: "
                            + menu.dataProvider[choice] + " fits its list (" + menu.textField.textWidth + ")");
                    }
                    menu.selectedIndex = 0;
                }
                for (i = 2; i < controls.length; ++i)
                {
                    var box:* = controls[i];
                    box.validateNow();
                    var end:Number = box.x + box.textField.x + box.textField.textWidth + 4;
                    require(box.textField.numLines == 1 && end <= panel.width, "Vulkan options: " + box.label
                        + " on one line inside the panel (to " + end + " of " + panel.width + ")");
                    widest = Math.max(widest, end);
                }
                // the exe's texts in that dictionary: the button sized to its text (the preset buttons' width at least)
                hudTexts(root, t);
                require(c.getChildByName("_srp_borderless").tipData.name == t[57] && c._vsync.tipData.name == t[58],
                    "Borderless and Vertical sync use the active language");
                row.validateNow();
                require(row.label == t[19] && row.textField.textWidth + 4 <= row.textField.width * row.scaleX
                    && row.width >= optimal.width - 0.5 && row.width <= list.width, "Vulkan options: " + t[19]
                    + " fits its button (" + row.textField.textWidth + " of " + row.textField.width * row.scaleX + ", "
                    + row.width + " wide)");
            }
            // Vulkan saved and running (DXVK at the start), so only an option makes the note
            graphicsTab(settings, "1", "1");
            hudTexts(root);
            require(!settings.btn_accept.enabled && list.selectedIndex == 1 && row.enabled, "Vulkan options: the texts' check left nothing pending");
            // presses, decided by where they land, the panel container their target (what the game sends: a press
            // anywhere over the popup has it): in the panel's rectangle and on its open list it stays, on the
            // button it closes (and that press's own click opens nothing), anywhere else it closes
            var pressAt:Function = function(target:*, x:Number, y:Number):void {
                var local:* = target.globalToLocal(new Point(x, y));
                target.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN, true, false, local.x, local.y));
            };
            var spot:Rectangle = controls[2].getBounds(content.stage);
            pressAt(panel, spot.left + 8, spot.top + 8);
            require(panel.stage != null, "Vulkan options: a press in the panel keeps it");
            controls[0].open();
            var open:DisplayObject = openList(content.stage);
            require(open != null, "Vulkan options: the frame rate list opens");
            spot = open.getBounds(content.stage);
            pressAt(open, spot.left + 10, spot.bottom - 6);
            require(panel.stage != null, "Vulkan options: a press on the panel's open list keeps the panel");
            controls[0].close();
            var onButton:Rectangle = row.getBounds(content.stage);
            pressAt(panel, onButton.left + onButton.width / 2, onButton.top + onButton.height / 2);
            require(panel.stage == null, "Vulkan options: a press on the button, the panel its target, closes the panel");
            click(row);
            require(panel.stage == null, "Vulkan options: that press's own click opens nothing");
            click(row);
            require(panel.stage != null, "Vulkan options: the next click of the button opens it");
            pressAt(panel, onButton.right + 12, onButton.top + onButton.height / 2);
            require(panel.stage == null, "Vulkan options: a press right of the button (the tab's frame, the panel its "
                + "target) closes the panel");
            click(row);
            require(panel.stage != null, "Vulkan options: a click of the button after it opens it");
            pressAt(c.slider_gamma, c.slider_gamma.getBounds(content.stage).left + 5, c.slider_gamma.getBounds(content.stage).bottom - 5);
            require(panel.stage == null, "Vulkan options: a press outside closes the panel");
            click(row);
            // the button keeps its pointer and its held frames through its own roll-out (a state it draws on the
            // stage's render)
            row.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
            row.validateNow();
            row.dispatchEvent(new Event(Event.RENDER));
            require(panel.stage != null && row.mouseEnabled && row.currentLabel == "down",
                "Vulkan options: the button held down while open, its roll-out too (" + row.currentLabel + ")");
            // the button's own press (its target the button): closed by it, its click opening nothing
            pressAt(row, onButton.left + onButton.width / 2, onButton.top + onButton.height / 2);
            click(row);
            row.validateNow();
            require(panel.stage == null && row.mouseEnabled && arrow.scaleY > 0 && row.currentLabel != "down",
                "Vulkan options: the button's own press closes it, its click opening nothing, the button back ("
                + row.currentLabel + "), its arrow down");
            // Esc (MainMenu's key handler asks Settings.closePanel first; a test player's stage takes no
            // key event dispatched to it): the panel closes, the window stays; with no panel open nothing
            click(row);
            require(settings.closePanel() && panel.stage == null && settings.visible,
                "Vulkan options: Esc closes the panel, the window stays");
            require(!settings.closePanel(), "Vulkan options: Esc with no panel open is the window's");
            // a list of the panel open: closing the panel (Esc, the window hidden, DirectX 11 picked) closes it too
            click(row);
            controls[1].open();
            require(openList(content.stage) != null, "Vulkan options: the overlay list opens");
            settings.closePanel();
            require(panel.stage == null && openList(content.stage) == null && !controls[1].selected,
                "Vulkan options: Esc with a list of the panel open closes the list with the panel");
            // DirectX 11 picked while it is open: closed, greyed
            click(row);
            pick(list, 0);
            row.validateNow();
            require(panel.stage == null && !row.enabled, "Vulkan options: DirectX 11 picked closes the panel and greys the row");
            pick(list, 1);
            // a change pending until Apply, Cancel dropping it
            require(!settings.btn_accept.enabled, "Vulkan options: nothing pending before a change");
            controls[2].selected = true;
            require(settings.btn_accept.enabled, "Vulkan options: Reduce input lag checked is a change");
            click(settings.btn_cancel);
            require(!controls[2].selected && !settings.btn_accept.enabled, "Vulkan options: Cancel unchecks it");
            // in the open panel (a list opens on the stage only)
            click(row);
            pick(controls[0], 3);
            controls[4].selected = false;
            settings.closePanel();
            require(settings.btn_accept.enabled && !note.visible, "Vulkan options: 144 and the dedicated GPU off are a change, no note yet");
            click(settings.btn_accept);
            require(!settings.btn_accept.enabled && controls[0].selectedIndex == 3 && !controls[4].selected && note.visible,
                "Vulkan options: Apply saves them; the note (saved is not what runs)");
            // the exe's answers: what it saved, and running DXVK with what the start had
            graphicsTab(settings, "1", "1", ["3", "0", "0", "0", "0"], ["0", "0", "0", "0", "1"]);
            require(note.visible && controls[0].selectedIndex == 3 && !controls[4].selected,
                "Vulkan options: DXVK running with other options: the note");
            graphicsTab(settings, "1", "1", ["3", "0", "0", "0", "0"]);
            require(!note.visible, "Vulkan options: saved as running: no note");
            graphicsTab(settings, "0");
            require(!row.enabled && !note.visible && !settings.btn_accept.enabled && panel.stage == null,
                "Vulkan options: back to DirectX 11, nothing pending");
            trace("SETTINGS Graphics: Vulkan options' panel " + bounds + " under the row " + rowBounds + "; widest checkbox to "
                + widest + " of " + panel.width);
        }

        private function check():void
        {
            // [[the hit marker list's first choice, scores' label, the group's heading, "Language:", its restart note, "Hide quests",
            //   the crosshair list's three choices, "Static minimap", the minimap position list's three
            //   (st_minimap_off, _bottom, _top)], ...] for every dictionary
            texts = JSON.parse(loaderInfo.parameters.texts) as Array;
            var root:* = loader.content;
            var settings:* = root.settings_window;
            var content:MovieClip = settings.settings_content;
            var c:* = content;
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            // the tab's own headings as the exe names them (st_options_friends, ...)
            try
            {
                root.set_labels([{name: "gameplay_options_type", label: "Gameplay"}, {name: "controllers_options_type", label: "Controls"},
                    {name: "video_options_type", label: "Graphics"}, {name: "sound_options_type", label: "Sound"},
                    {name: "button_optimal_video", label: "Optimal"}, {name: "button_default_video", label: "Default"},
                    {name: "settings_label", label: "Settings"}, {name: "button_apply", label: "Apply"},
                    {name: "button_exit", label: "Exit"}, {name: "button_cancel", label: "Cancel"},
                    {name: "s_friends", label: "Friends:"}, {name: "s_cross", label: "Crosshair:"},
                    {name: "s_quest_propgress", label: "Quest progress:"}]);
            }
            catch (error:Error)
            {
                // the tab bar's change calls the exe, which a test player lacks
            }
            // the exe's settings: the stock English labels, each with a setter that records what the
            // menu gives the exe (and gives it back, as the game's do)
            var given:Array = [];
            var settingsList:Array = [];
            var values:Array = [];
            for (var i:int = 0; i < 16; ++i)
            {
                settingsList.push({label: STOCK_LABELS[i] || "option " + i, setter: setterOf(i, given)});
                values.push({id: i, value: 0});
            }
            // the stock defaults: quest progress shown (10), the transparency at 1 (11); the crosshair static (7)
            values[10].value = 1;
            values[11].value = 1;
            values[7].value = 1;
            // the minimap position list's choices (st_minimap_off, _bottom, _top), the lower left corner
            settingsList[9].dataProvider = [texts[0][10], texts[0][11], texts[0][12]];
            values[9].value = 1;
            root.set_settings(0, settingsList);
            root.set_values(0, values);
            root.srp_language(texts[0][3], "Applies after restart.", "english", "english", "english", "English",
                "ukrainian", "Українська");
            root.show_settings(true);
            if (loaderInfo.parameters.displayHints)
            {
                // In the game the answer comes before SrpExe.call returns,
                // even on the first visit, before the tab has finished binding.
                var api:Object = domain.getDefinition("SrpExe");
                var replies:int = 0;
                var firstReply:Boolean = false;
                api.standIn = function(name:String, value:String):void {
                    if (name != "srp_hud_texts" || replies++ > 0) return;
                    hudTexts(root);
                    var detail:* = settings.settings_content.getChildByName("_distance_detail");
                    firstReply = detail != null && detail.tipData != null;
                };
                checkLowLatency();
                api.standIn = null;
                require(firstReply, "Distance detail needs its hint on the first reply");
                checkEffectsPage(settings);
                checkNeeds(settings, 0, function():void { checkDisplayHint(0); });
                return;
            }

            var boxes:Array = [];
            for each (var name:String in NAMES)
            {
                var box:* = content.getChildByName("_" + name);
                require(box != null && !box.visible, name + ": the checkbox waits for the exe's answer");
                boxes.push(box);
            }
            var cross:* = content.getChildByName("_srp_crosshair");
            require(cross != null && !cross.visible, "the crosshair list waits for the exe's answers");
            var hits:* = content.getChildByName("_srp_hit_markers");
            require(hits != null && !hits.visible, "the hit marker list waits for the exe's answer");
            var hitAnswer:Function = function(saved:String):void {
                root.srp_check_option("srp_hide_hit_markers", "", saved, saved, texts[0][HIT_CHOICES[0]],
                    texts[0][HIT_CHOICES[1]], texts[0][HIT_CHOICES[2]]);
            };
            root.srp_check_option("srp_hide_hit_markers", "", "3", "3", "a", "b", "c");
            require(!hits.visible, "the hit marker list ignores an index past its choices");
            hitAnswer("0");
            require(hits.visible && hits.alpha == 1 && hits.dataProvider.length == 3 && hits.selectedIndex == 0
                && hits.dataProvider[0] == texts[0][0] && hits.dataProvider[1] == texts[0][35] && hits.dataProvider[2] == texts[0][36]
                && !settings.btn_accept.enabled, "the hit marker list: the exe's three choices, the saved one (All) shown");
            for (i = 0; i < NAMES.length; ++i)
            {
                root.srp_check_option(NAMES[i], texts[0][LABELS[i]], "0");
                require(boxes[i].visible && boxes[i].alpha == 1, NAMES[i] + ": on the gameplay tab");
                require(boxes[i].label == texts[0][LABELS[i]], NAMES[i] + ": its label is the exe's: " + boxes[i].label);
                require(!boxes[i].selected, NAMES[i] + ": the saved state (off) is shown");
            }
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "0");
            require(!cross.visible, "the crosshair list waits for its texts");
            // the tank's checkbox (patch 252) from its answer
            var tankBox:* = content.getChildByName("_" + TANK);
            require(tankBox != null && !tankBox.visible, TANK + ": the checkbox waits for the exe's answer");
            root.srp_check_option(TANK, texts[0][TANK_LABEL], "0");
            require(tankBox.visible && tankBox.alpha == 1 && tankBox.label == texts[0][TANK_LABEL] && !tankBox.selected
                && !settings.btn_accept.enabled, TANK + ": shown with the exe's label, off, nothing pending");
            hudTexts(root);
            require(!settings.btn_accept.enabled, "nothing to apply after the answers");
            var heading:TextField = content.getChildByName("_srp_check_group") as TextField;
            require(heading != null && heading.visible && heading.text == texts[0][2], "the group's heading is the exe's: " + (heading ? heading.text : null));
            require(cross.visible && cross.dataProvider.length == 3 && cross.dataProvider[0] == texts[0][6]
                && cross.dataProvider[1] == texts[0][7] && cross.dataProvider[2] == texts[0][8], "the crosshair list: the three choices");
            require(c._setter_static_show_quests.label == texts[0][5] && c._setter_static_minimap.label == texts[0][9],
                "the stock quest progress and minimap checkboxes labelled Hide quests and Static minimap");
            root.srp_check_option("srp_no_such", "x", "1");
            require(!boxes.some(function(b:*, ...rest):Boolean { return b.selected; }) && !settings.btn_accept.enabled,
                "another name changes nothing");

            // the field of view (patch 83's uro_fov): shown once the exe answers, the stock slider in its range
            var fovSlider:* = content.getChildByName("_srp_fov");
            require(fovSlider != null && !fovSlider.visible, "the field of view waits for the exe's answer");
            root.srp_slider_option("uro_fov", texts[0][29], "65", "50", "100");
            require(fovSlider.visible && fovSlider.alpha == 1 && fovSlider.textField.text == texts[0][29] + ":"
                && fovSlider.slider.minimum == 50 && fovSlider.slider.maximum == 100 && fovSlider.selectedIndex == 65
                && !settings.btn_accept.enabled, "the field of view: the exe's label (a colon), range 50 to 100 and value 65, "
                + "nothing pending (" + fovSlider.textField.text + ", " + fovSlider.selectedIndex + ")");
            checkLayout(content, boxes, texts, stockOf(content), "at rest");
            checkTankToggle(root, settings, content);
            fovSlider.slider.value = 90;
            require(fovSlider.selectedIndex == 90 && settings.btn_accept.enabled, "the field of view moved to 90: a change");
            click(settings.btn_cancel);
            require(fovSlider.selectedIndex == 65 && !settings.btn_accept.enabled, "the field of view: Cancel puts 65 back");
            fovSlider.slider.value = 90;
            click(settings.btn_accept);
            require(fovSlider.selectedIndex == 90 && !settings.btn_accept.enabled, "the field of view: Apply saves 90");
            root.srp_slider_option("uro_fov", texts[0][29], "90", "50", "100");
            require(fovSlider.selectedIndex == 90 && !settings.btn_accept.enabled, "the field of view: the exe's answer keeps 90");
            root.srp_slider_option("uro_fov", texts[0][29], "65", "50", "100");
            root.srp_slider_option("uro_fov", texts[0][29], "65", "100", "50");
            require(fovSlider.selectedIndex == 65 && !settings.btn_accept.enabled, "the field of view: an answer with no range is "
                + "ignored");
            trace("SETTINGS field of view: Gameplay, the stock slider at " + fovSlider.x + "," + fovSlider.y + ", Apply and Cancel");
            checkWeaponView(root, settings, content, texts);
            // the restart note beside Apply while a saved language is not the running one, the tab as it was
            var restartNote:DisplayObject = settings.getChildByName("_srp_restart_note");
            require(restartNote != null && !restartNote.visible, "the restart note hidden while the saved language runs");
            root.srp_language(texts[0][3], "Applies after restart.", "ukrainian", "english", "english", "English",
                "ukrainian", "Українська");
            checkRestartNote(settings, "Language");
            checkLayout(content, boxes, texts, stockOf(content), "the restart note shown");
            root.srp_language(texts[0][3], "Applies after restart.", "english", "english", "english", "English",
                "ukrainian", "Українська");
            require(!restartNote.visible, "the restart note hidden again");
            checkLayout(content, boxes, texts, stockOf(content), "the note hidden again");
            var invite:DisplayObject = content["_setter_invite"];
            for each (box in boxes)
            {
                require(Math.abs(box.width - invite.width) < 1 && Math.abs(box.height - invite.height) < 1,
                    box.name + ": the tab's checkbox at its size: " + box.width + "x" + box.height + " (" + invite.width + "x" + invite.height + ")");
            }
            // every dictionary's three choices inside the list
            var choices:Object = cross.dataProvider;
            for each (var row:Array in texts)
            {
                cross.dataProvider = new (domain.getDefinition("scaleform.clik.data.DataProvider") as Class)([row[6], row[7], row[8]]);
                for (i = 0; i < 3; ++i)
                {
                    cross.selectedIndex = i;
                    cross.validateNow();
                    // the field is counter-scaled: its width is in the list's units, its text in the screen's
                    require(cross.textField.textWidth + 4 < cross.textField.width * cross.scaleX, row[6 + i] + " fits the crosshair list ("
                        + cross.textField.textWidth + " of " + cross.textField.width * cross.scaleX + ")");
                }
            }
            // every dictionary's hit marker choices inside their list
            for each (row in texts)
            {
                hits.dataProvider = new (domain.getDefinition("scaleform.clik.data.DataProvider") as Class)(
                    HIT_CHOICES.map(function(n:int, ...rest):String { return row[n]; }));
                for (i = 0; i < 3; ++i)
                {
                    hits.selectedIndex = i;
                    hits.validateNow();
                    require(hits.textField.textWidth + 4 < hits.textField.width * hits.scaleX, row[HIT_CHOICES[i]]
                        + " fits the hit marker list (" + hits.textField.textWidth + " of " + hits.textField.width * hits.scaleX + ")");
                }
            }
            hitAnswer("0");
            // every dictionary's minimap position choices inside their list
            var position:* = c._setter_static_minimap_position;
            var positions:Object = position.dataProvider;
            var shownPosition:int = position.selectedIndex;
            var widest:String = "", widestWidth:Number = 0;
            for each (row in texts)
            {
                position.dataProvider = new (domain.getDefinition("scaleform.clik.data.DataProvider") as Class)([row[10], row[11], row[12]]);
                for (i = 0; i < 3; ++i)
                {
                    position.selectedIndex = i;
                    position.validateNow();
                    require(position.textField.textWidth + 4 < position.textField.width * position.scaleX, row[10 + i]
                        + " fits the minimap position list (" + position.textField.textWidth + " of " + position.textField.width * position.scaleX + ")");
                    if (position.textField.textWidth > widestWidth)
                    {
                        widest = row[10 + i];
                        widestWidth = position.textField.textWidth;
                    }
                }
            }
            trace("SETTINGS minimap position list: every dictionary's choices fit, the widest " + widest + " (" + widestWidth + " of "
                + position.textField.width * position.scaleX + ")");
            position.dataProvider = positions;
            position.selectedIndex = shownPosition;
            position.validateNow();
            hudTexts(root);
            root.set_values(0, values);
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "0");
            require(!settings.btn_accept.enabled, "nothing pending after the texts' check");

            // Hide quests: the stock quest progress inverted
            var quests:* = c._setter_static_show_quests;
            require(!quests.selected, "the stock default (quest progress shown) is Hide quests unchecked");
            values[10].value = 0;
            root.set_values(0, values);
            require(quests.selected && !settings.btn_accept.enabled, "quest progress off (0) is Hide quests checked");
            values[10].value = 1;
            root.set_values(0, values);
            require(!quests.selected, "and on (1) unchecked again");
            given.length = 0;
            quests.selected = true;
            require(given.length == 1 && given[0][0] == 10 && given[0][1] == false && quests.selected && settings.btn_accept.enabled,
                "checking Hide quests gives the exe quest progress off (" + given + "), Apply enabled");
            quests.selected = false;
            require(given[given.length - 1][1] == true && !settings.btn_accept.enabled, "unchecking it gives it on again, nothing pending");
            quests.selected = true;
            click(settings.btn_cancel);
            root.set_values(0, values);
            require(!quests.selected && !settings.btn_accept.enabled, "Cancel: the stock value (shown) back, Hide quests unchecked");
            quests.selected = true;
            click(settings.btn_accept);
            require(quests.selected && !settings.btn_accept.enabled, "Apply keeps Hide quests checked");
            values[10].value = 0;
            root.set_values(0, values);
            require(quests.selected && !settings.btn_accept.enabled, "the exe's value after Apply (off) is Hide quests checked");
            trace("SETTINGS Hide quests: the stock quest progress inverted through the setter, Apply and Cancel");

            // the crosshair list: Dynamic and Static are the stock checkbox, Hidden is patch 83's
            var stockBox:* = c._setter_static_cross;
            require(crosshair(content).join() == "1,true", "the stock static crosshair is Static: " + crosshair(content));
            values[7].value = 0;
            root.set_values(0, values);
            require(crosshair(content).join() == "0,false" && !settings.btn_accept.enabled, "the stock dynamic crosshair is Dynamic");
            values[7].value = 1;
            root.set_values(0, values);
            given.length = 0;
            pick(cross, 0);
            require(crosshair(content).join() == "0,false" && given.length == 1 && given[0].join() == "7,false" && settings.btn_accept.enabled,
                "picking Dynamic unchecks the stock checkbox, given to the exe (" + given + "), Apply enabled");
            click(settings.btn_cancel);
            root.set_values(0, values);
            require(crosshair(content).join() == "1,true" && !settings.btn_accept.enabled, "Cancel: Static back");
            given.length = 0;
            pick(cross, 2);
            require(crosshair(content).join() == "2,true" && given.length == 0 && settings.btn_accept.enabled,
                "picking Hidden leaves the stock checkbox (Static), Apply enabled");
            click(settings.btn_accept);
            require(crosshair(content).join() == "2,true" && !settings.btn_accept.enabled, "Apply saves Hidden");
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "1");
            root.set_values(0, values);
            require(crosshair(content).join() == "2,true" && !settings.btn_accept.enabled, "the exe's answers keep Hidden");
            pick(cross, 0);
            require(crosshair(content).join() == "0,false" && settings.btn_accept.enabled, "from Hidden, Dynamic: the stock checkbox unchecked, pending");
            click(settings.btn_cancel);
            root.set_values(0, values);
            require(crosshair(content).join() == "2,true" && !settings.btn_accept.enabled, "Cancel: Hidden back, the stock value Static kept");
            pick(cross, 1);
            require(crosshair(content).join() == "1,true" && settings.btn_accept.enabled, "from Hidden, Static: pending (Hidden dropped)");
            click(settings.btn_accept);
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "0");
            require(crosshair(content).join() == "1,true" && !settings.btn_accept.enabled, "Apply: Static, Hidden off");
            values[7].value = 0;
            root.set_values(0, values);
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "1");
            require(crosshair(content).join() == "2,false", "saved Hidden over a dynamic stock crosshair: Hidden");
            root.srp_check_option("srp_hide_crosshair", texts[0][8], "0");
            require(crosshair(content).join() == "0,false" && !settings.btn_accept.enabled, "Hidden off again: back to Dynamic, the stock value it kept");
            values[7].value = 1;
            root.set_values(0, values);
            // a transient: it opens on top and a press outside closes it
            cross.open();
            require(cross.selected && content.stage.getObjectsUnderPoint(new (domain.getDefinition("flash.geom.Point") as Class)(cross.localToGlobal(new (domain.getDefinition("flash.geom.Point") as Class)(5, cross.height + 15)).x, cross.localToGlobal(new (domain.getDefinition("flash.geom.Point") as Class)(5, cross.height + 15)).y)).length > 0, "the crosshair list opens (its list under it)");
            stage.dispatchEvent(new (domain.getDefinition("flash.events.MouseEvent") as Class)("mouseDown", true, false, 5, 5));
            if (cross.selected)
            {
                content.stage.dispatchEvent(new (domain.getDefinition("flash.events.MouseEvent") as Class)("mouseDown", true, false, 5, 5));
            }
            require(!cross.selected, "a press outside closes the crosshair list");
            trace("SETTINGS crosshair list: Dynamic/Static the stock checkbox, Hidden patch 83's, Apply and Cancel, closes outside");

            // the hit marker list: a pick pending until Apply, Cancel puts the saved one back
            pick(hits, 1);
            require(hits.selectedIndex == 1 && settings.btn_accept.enabled, "Kill marker only picked: Apply enabled");
            pick(hits, 0);
            require(!settings.btn_accept.enabled, "All picked back: nothing pending");
            pick(hits, 2);
            click(settings.btn_cancel);
            require(hits.selectedIndex == 0 && !settings.btn_accept.enabled, "Cancel: All back");
            pick(hits, 1);
            click(settings.btn_accept);
            require(hits.selectedIndex == 1 && !settings.btn_accept.enabled, "Apply saves Kill marker only");
            hitAnswer("1");
            require(hits.selectedIndex == 1 && !settings.btn_accept.enabled && crosshair(content).join() == "1,true",
                "the exe's answer keeps it, the crosshair list unchanged");
            pick(hits, 2);
            require(settings.btn_accept.enabled, "from Kill marker only, Hidden: pending");
            click(settings.btn_accept);
            hitAnswer("2");
            require(hits.selectedIndex == 2 && !settings.btn_accept.enabled, "Apply: Hidden");
            hitAnswer("0");
            require(hits.selectedIndex == 0 && !settings.btn_accept.enabled, "the exe's All shown");
            trace("SETTINGS hit marker list: three choices, each pending until Apply, Cancel");

            for (i = 0; i < boxes.length; ++i)
            {
                box = boxes[i];
                var others:Array = boxes.filter(function(b:*, ...rest):Boolean { return b != box; });
                box.selected = true;
                require(settings.btn_accept.enabled && settings.btn_cancel.label == "Cancel", NAMES[i] + ": a toggle enables Apply and Cancel");
                box.selected = false;
                require(!settings.btn_accept.enabled && settings.btn_cancel.label == "Exit", NAMES[i] + ": toggling back: nothing to apply");
                box.selected = true;
                click(settings.btn_cancel);
                require(!box.selected && !settings.btn_accept.enabled, NAMES[i] + ": Cancel puts the saved state back");
                box.selected = true;
                click(settings.btn_accept);
                require(box.selected && !settings.btn_accept.enabled
                    && !others.some(function(b:*, ...rest):Boolean { return b.selected; }), NAMES[i] + ": Apply saves the toggle, the others unchanged");
                box.selected = false;
                require(settings.btn_accept.enabled, NAMES[i] + ": unchecking a saved on is a change");
                click(settings.btn_cancel);
                require(box.selected, NAMES[i] + ": Cancel: the saved on again");
                root.srp_check_option(NAMES[i], texts[0][LABELS[i]], "0");
                require(!box.selected && !settings.btn_accept.enabled, NAMES[i] + ": the exe's answer sets the saved state");
            }
            trace("SETTINGS a toggle is pending until Apply; Cancel drops it; each box on its own");

            values[10].value = 1;
            // the restart note (a saved language not the running one) stays on every tab
            root.srp_language(texts[0][3], "Applies after restart.", "ukrainian", "english", "english", "English",
                "ukrainian", "Українська");
            content.gotoAndStop(2);
            root.set_settings(0, settingsList);
            root.set_values(0, values);
            require(!boxes.some(function(b:*, ...rest):Boolean { return b.visible; }) && !cross.visible && !hits.visible,
                "not on another tab");
            require(restartNote.visible, "the restart note on another tab too");
            content.gotoAndStop(1);
            root.set_settings(0, settingsList);
            root.set_values(0, values);
            require(boxes.every(function(b:*, ...rest):Boolean { return b.visible; }) && cross.visible && hits.visible
                && hits.selectedIndex == 0, "back on the gameplay tab");
            require(restartNote.visible, "the restart note back on the gameplay tab");
            root.srp_language(texts[0][3], "Applies after restart.", "english", "english", "english", "English",
                "ukrainian", "Українська");
            require(!restartNote.visible && !settings.btn_accept.enabled, "the restart note hidden again, nothing pending");
            require(c._setter_static_show_quests.label == texts[0][5] && !c._setter_static_show_quests.selected
                && crosshair(content).join() == "1,true", "the new tab content: Hide quests and the crosshair list as before");
            var panelIndex:int = content.getChildIndex(content.bottomContainer);
            require(content.getChildIndex(boxes[0]) > panelIndex && content.getChildIndex(cross) > panelIndex,
                "the HUD controls over the bottom panel after a tab change");
            checkLayout(content, boxes, texts, stockOf(content), "after a tab change");
            trace("SETTINGS tabs pass");
            gameplay = [settingsList, values];


            var fontName:String = boxes[0].textField.getTextFormat().font;
            var font:Font = null;
            for each (var fontClass:String in ["CalibriBold", "FontTB", "Calibri", "FontT"])
            {
                if (!domain.hasDefinition(fontClass)) continue;
                var candidate:Font = new (domain.getDefinition(fontClass) as Class)() as Font;
                if (candidate.fontName == fontName) font = candidate;
            }
            if (font == null)
            {
                trace("SETTINGS the label's font " + fontName + " is not a class of the menu: glyphs not checked");
                return;
            }
            var missing:String = "";
            for each (row in texts)
            {
                for each (var text:String in row)
                {
                    for (i = 0; i < text.length; ++i)
                    {
                        var letter:String = text.charAt(i);
                        if (letter != " " && letter != "\n" && !font.hasGlyphs(letter) && missing.indexOf(letter) < 0) missing += letter;
                    }
                }
            }
            require(missing == "", fontName + " lacks " + missing);
            trace("SETTINGS " + fontName + " has the glyphs of every dictionary's texts");
        }

        // The controls tab as the exe gives it: Invert mouse, Mouse sensitivity (its range), the
        // default button and the three key lists (their rows as applyKeys sizes them).
        private function controls(root:*, settings:*, domain:ApplicationDomain, sensitivity:Number):void
        {
            var c:* = settings.settings_content;
            var given:Array = [];
            frame2(settings);
            root.set_settings(1, [{label: "Invert mouse", setter: setterOf(0, given)},
                {label: "Mouse sensitivity", setter: setterOf(1, given), dataProvider: {minimum: 0.01, maximum: 10, snapInterval: 0.01}},
                {label: "Default settings", setter: setterOf(2, given)}, {label: ""}, {label: ""}, {label: ""}]);
            root.set_values(1, [{id: 0, value: 0}, {id: 1, value: sensitivity}]);
            keys(settings, domain);
        }

        // The controls frame (the tab bar's change calls the exe first, which a test player lacks).
        private function frame2(settings:*):void
        {
            try
            {
                settings.tabs.selectedIndex = 1;
            }
            catch (error:Error)
            {
            }
            if (settings.settings_content.currentFrame != 2) settings.settings_content.gotoAndStop(2);
        }

        // The key lists filled after the tab's bind, as applyKeys fills them: 5 lobby keys, 2 chat keys,
        // 35 game keys (the build's counts: the game's 32 game keys, its push-to-talk, which patch 66
        // lists with them, and the two rows patch 62 adds).
        private function keys(settings:*, domain:ApplicationDomain):void
        {
            var c:* = settings.settings_content;
            var DP:Class = domain.getDefinition("scaleform.clik.data.DataProvider") as Class;
            var rows:Function = function(n:int, group:int):Array {
                var out:Array = [];
                for (var i:int = 0; i < n; ++i) out.push({action_id: 100 * group + i, group_id: group, type: 1, label: "Action " + i, key: ""});
                return out;
            };
            c.keysLobby.dataProvider = new DP(rows(5, 0));
            c.keysChat.dataProvider = new DP(rows(2, 1));
            c.keysGame.dataProvider = new DP(rows(35, 2));
            c.keysLobby.height = 5 * c.keysLobby.rowHeight;
            c.keysChat.height = 2 * c.keysChat.rowHeight;
        }

        // "Lock vertical sensitivity" and "Vertical sensitivity" (exe patch 112,
        // docs/notes/mouse-pitch.md) on the controls tab: waiting for the exe's answers; ticked (the
        // default), the vertical slider greyed and showing the main one x 0.5625 as it is dragged;
        // unticked, its own from that value, the main one staying when it is dragged; pending until
        // Apply, Cancel putting the saved state back; the exe's answers; the tab's left column (main
        // slider, the box, the vertical slider, Invert mouse) spaced as the tab's own, every
        // dictionary's labels inside it; the key lists hidden (the Bindings window has them).
        private function checkControls(root:*, settings:*, texts:Array, domain:ApplicationDomain):void
        {
            var c:* = settings.settings_content;
            var LOCKED:String = "srp_mouse_vertical_locked";
            // what the greyed slider shows: the main one x 0.5625, to the slider's 0.01
            var shown:Function = function(main:Number):Number { return Math.round(main * 0.5625 / 0.01) * 0.01; };
            controls(root, settings, domain, 1.25);
            var box:* = c.getChildByName("_" + LOCKED);
            var vertical:* = c.getChildByName("_srp_mouse_vertical");
            var main:* = c._slider_mouse_sens;
            require(box != null && vertical != null && !box.visible && !vertical.visible,
                "controls: the box and the vertical slider wait for the exe's answers");
            root.srp_check_option(LOCKED, texts[0][17], "1");
            require(box.visible && !vertical.visible, "controls: the box shown at its answer, the slider waits for its own");
            root.srp_slider_option("srp_mouse_vertical", texts[0][18], "100");
            require(vertical.visible && vertical.alpha < 1 && !vertical.slider.enabled && box.selected
                && box.label == texts[0][17] && vertical.textField.text == texts[0][18],
                "controls: both shown, labelled the exe's; ticked (locked): the vertical slider greyed and inactive");
            require(close(vertical.selectedIndex, 0.7) && close(main.selectedIndex, 1.25) && !settings.btn_accept.enabled,
                "controls: locked, the vertical slider shows the main one x 0.5625 (1.25 -> 0.70), nothing pending: "
                + vertical.selectedIndex);
            require(vertical.slider.minimum == main.slider.minimum && vertical.slider.maximum == main.slider.maximum
                && vertical.slider.snapInterval == main.slider.snapInterval, "controls: the main slider's range");
            // drag the main one: the vertical follows at x 0.5625
            main.slider.value = 2.5;
            require(close(main.selectedIndex, 2.5) && close(vertical.selectedIndex, shown(2.5)), "controls: locked, dragging the "
                + "main slider moves the vertical one with it (2.5 -> " + vertical.selectedIndex + ")");
            main.slider.value = 0.7;
            require(close(vertical.selectedIndex, shown(0.7)), "controls: and again (0.7 -> " + vertical.selectedIndex + ")");
            // untick: its own from the value shown; drag the vertical one: the main stays
            var from:Number = vertical.selectedIndex;
            box.selected = false;
            require(vertical.alpha == 1 && vertical.slider.enabled && close(vertical.selectedIndex, from) && settings.btn_accept.enabled,
                "controls: unticked, the vertical slider active at the value it showed (" + from + "), Apply enabled");
            vertical.slider.value = 3.1;
            require(close(vertical.selectedIndex, 3.1) && close(main.selectedIndex, 0.7), "controls: unlocked, dragging the vertical "
                + "slider leaves the main one: " + main.selectedIndex);
            main.slider.value = 1.5;
            require(close(vertical.selectedIndex, 3.1) && close(main.selectedIndex, 1.5), "controls: unlocked, dragging the main "
                + "slider leaves the vertical one: " + vertical.selectedIndex);
            click(settings.btn_cancel);
            require(box.selected && vertical.alpha < 1 && close(vertical.selectedIndex, shown(main.selectedIndex))
                && !settings.btn_accept.enabled, "controls: Cancel: locked again, following the main one x 0.5625");
            box.selected = false;
            vertical.slider.value = 3.1;
            click(settings.btn_accept);
            require(!box.selected && close(vertical.selectedIndex, 3.1) && !settings.btn_accept.enabled, "controls: Apply keeps it unlocked at 3.1");
            root.srp_check_option(LOCKED, texts[0][17], "0");
            root.srp_slider_option("srp_mouse_vertical", texts[0][18], "310");
            require(!box.selected && close(vertical.selectedIndex, 3.1) && vertical.slider.enabled && !settings.btn_accept.enabled,
                "controls: the exe's answers (unlocked, 310) keep it, nothing pending");
            vertical.slider.value = 4;
            require(settings.btn_accept.enabled, "controls: unlocked, a vertical move is pending");
            vertical.slider.value = 3.1;
            require(!settings.btn_accept.enabled, "controls: and back at the saved value, nothing pending");
            box.selected = true;
            require(vertical.alpha < 1 && !vertical.slider.enabled && close(vertical.selectedIndex, shown(main.selectedIndex))
                && settings.btn_accept.enabled, "controls: ticked, the vertical slider follows the main one x 0.5625 again, greyed, pending");
            click(settings.btn_cancel);
            require(!box.selected && close(vertical.selectedIndex, 3.1) && vertical.slider.enabled && !settings.btn_accept.enabled,
                "controls: Cancel: unlocked at the saved 3.1 again");
            box.selected = true;
            click(settings.btn_accept);
            root.srp_check_option(LOCKED, texts[0][17], "1");
            require(box.selected && close(vertical.selectedIndex, shown(main.selectedIndex)) && !settings.btn_accept.enabled,
                "controls: Apply locked: following the main slider x 0.5625, nothing pending");
            trace("SETTINGS controls: locked follows the main slider x 0.5625, unlocked is its own, pending until Apply, "
                + "Cancel reverts");
            require(!settings.btn_accept.enabled, "controls: nothing pending after the toggles");

            // the layout: a new visit of the frame as the game makes it
            c.gotoAndStop(1);
            controls(root, settings, domain, 1.25);
            root.srp_check_option("srp_mouse_vertical_locked", texts[0][17], "1");
            root.srp_slider_option("srp_mouse_vertical", texts[0][18], "100");
            require(!settings.btn_accept.enabled, "controls: nothing pending at a new visit of the frame");
            // the key bindings are the Bindings window's (SrpKeysWindow): the tab's lists and their headings hidden
            var left:Array = [main, box, vertical, c._setter_inverse_mouse];
            for (var i:int = 0; i < left.length; ++i)
            {
                require(left[i].visible, "controls: " + left[i].name + " shown");
                if (i + 1 < left.length)
                {
                    require(span(left[i])[1] <= span(left[i + 1])[0] + 1, "controls: " + left[i].name + " over " + left[i + 1].name);
                }
            }
            for each (var hidden:* in [c.keysGame, c.keysLobby, c.keysChat, c.s_lobby, c.s_chat_keys])
            {
                require(!hidden.visible, "controls: " + hidden.name + " hidden (the Bindings window has the keys)");
            }
            require(c.button_default_controls.visible && c.button_default_controls.y + c.button_default_controls.height <= 400,
                "controls: Default settings shown in the window");
            require(near(box.x, c._setter_inverse_mouse.x) && near(vertical.x, main.x),
                "controls: the box at Invert mouse's x, the vertical slider at the main one's");
            var edge:Number = 297;                       // the column divider
            for each (var row:Array in texts)
            {
                box.label = row[17];
                box.validateNow();
                require(box.x + box.textField.x + box.textField.textWidth < edge, "controls: " + row[17] + " ends in the left column");
                vertical.label = row[18];
                require(vertical.x + vertical.textField.x + vertical.textField.textWidth < edge, "controls: " + row[18] + " ends in the left column");
            }
            box.label = texts[0][17];
            box.validateNow();
            vertical.label = texts[0][18];
            trace("SETTINGS controls layout: slider " + main.y + ", box " + box.y + ", vertical " + vertical.y + ", invert "
                + c._setter_inverse_mouse.y + ", default settings " + c.button_default_controls.y);
        }

        // The two sliders at their borders (the stock mouse_sensitivity's 0.01 to 10, from its console
        // variable): locked, the greyed slider shows the main one x 0.5625 within its own range; unlocking at
        // either end starts from that value; unlocked, either slider at either end leaves the other; Apply,
        // the exe's answers and a new visit of the tab (Settings reopened) keep each value; after an Apply
        // unlocked, the lock's answer alone shows the vertical value Apply saved (what it gave the exe).
        private function checkBorders(root:*, settings:*, texts:Array, domain:ApplicationDomain):void
        {
            var c:* = settings.settings_content;
            var LOCKED:String = "srp_mouse_vertical_locked";
            var main:* = null;
            // Settings opened again: the exe's settings and answers bound anew (a test player's tab bar
            // cannot change the frame and bind in one go)
            var reopen:Function = function(value:Number, locked:String, vertical:String = null):void {
                controls(root, settings, domain, value);
                root.srp_check_option(LOCKED, texts[0][17], locked);
                if (vertical != null) root.srp_slider_option("srp_mouse_vertical", texts[0][18], vertical);
                main = c._slider_mouse_sens;               // the tab's new instance at each visit
            };
            reopen(1.25, "1", "100");
            var box:* = c.getChildByName("_" + LOCKED), vertical:* = c.getChildByName("_srp_mouse_vertical");
            var least:Number = main.slider.minimum, most:Number = main.slider.maximum;
            var valid:Function = function(v:Number):Boolean { return !isNaN(v) && v >= vertical.slider.minimum - 1e-9 && v <= vertical.slider.maximum + 1e-9; };
            require(close(least, 0.01) && close(most, 10), "borders: the main slider's range 0.01 to 10: " + least + " to " + most);
            for each (var end:Number in [least, most])
            {
                main.slider.value = end;
                var shown:Number = Math.round(end * 0.5625 / 0.01) * 0.01;
                require(box.selected && close(vertical.selectedIndex, shown) && valid(vertical.selectedIndex) && vertical.visible,
                    "borders: locked, the main slider at " + end + ": the greyed one shows " + vertical.selectedIndex + " (" + shown + "), in its range");
                box.selected = false;
                require(close(vertical.selectedIndex, shown) && vertical.slider.enabled && settings.btn_accept.enabled,
                    "borders: unlocked at main " + end + ": it starts from " + vertical.selectedIndex);
                click(settings.btn_accept);
                var saved:String = String(Math.round(shown * 100));
                reopen(end, "0");
                require(!box.selected && close(main.selectedIndex, end) && close(vertical.selectedIndex, shown) && !settings.btn_accept.enabled,
                    "borders: Apply and reopen at main " + end + ": unlocked at the saved " + vertical.selectedIndex + " (" + shown + ")");
                reopen(end, "0", saved);
                require(!box.selected && close(vertical.selectedIndex, shown) && !settings.btn_accept.enabled,
                    "borders: the exe's answer " + saved + " at main " + end + ": unlocked at " + vertical.selectedIndex);
                box.selected = true;
                click(settings.btn_accept);
                reopen(end, "1", saved);
                require(box.selected && close(vertical.selectedIndex, shown), "borders: locked again at main " + end);
            }
            // unlocked: either slider at either end leaves the other
            reopen(1.25, "0", "300");
            for each (end in [least, most])
            {
                vertical.slider.value = end;
                require(close(vertical.selectedIndex, end) && close(main.selectedIndex, 1.25) && valid(vertical.selectedIndex),
                    "borders: unlocked, the vertical slider at " + end + ", the main one stays 1.25: " + main.selectedIndex);
                click(settings.btn_accept);
                reopen(1.25, "0", String(Math.round(end * 100)));
                require(close(vertical.selectedIndex, end) && !box.selected && !settings.btn_accept.enabled,
                    "borders: Apply and reopen at vertical " + end + ": " + vertical.selectedIndex);
            }
            for each (end in [least, most])
            {
                var before:Number = vertical.selectedIndex;
                main.slider.value = end;
                require(close(main.selectedIndex, end) && close(vertical.selectedIndex, before), "borders: unlocked, the main slider at "
                    + end + ", the vertical one stays " + before + ": " + vertical.selectedIndex);
            }
            click(settings.btn_cancel);
            reopen(1.25, "1", "100");
            trace("SETTINGS borders: locked shows main x 0.5625 within range at 0.01 and 10 (0.01, 5.63); unlocking starts there; "
                + "unlocked ends leave the other slider; Apply and reopen keep the values");
        }

        // "Lock vertical sensitivity" and its slider through Apply and Cancel, against patch 112's
        // option store as mouse_pitch.rs keeps it (on_options_call): a call with a value saves it
        // when it is one ("1"/"0"; 1 to 1000 hundredths) and every call answers the saved value at
        // once, in the middle of whatever asked (SrpExe.standIn takes the movie's calls). The stock
        // exe's side as game_options::scaleform_callback has it: accept_changes is options_tab::apply
        // and its initialize_data (root.set_values of the tab), cancel_changes each item's revert
        // (root.set_value). A new visit of the tab is the tab bar's: the frame, the tab bound (its
        // place() asks the exe), then its values. Every path is checked on its own and reported.
        private function checkApplyCancel(root:*, settings:*, texts:Array, domain:ApplicationDomain):void
        {
            var c:* = settings.settings_content;
            var LOCKED:String = "srp_mouse_vertical_locked", VERTICAL:String = "srp_mouse_vertical";
            var exe:Object = {locked: true, vertical: 1.0, main: 1.25};
            var standIn:Function = function(name:String, value:String):void {
                if (name == LOCKED)
                {
                    if (value == "1" || value == "0") exe.locked = value == "1";
                    root.srp_check_option(LOCKED, texts[0][17], exe.locked ? "1" : "0");
                }
                else if (name == VERTICAL)
                {
                    if (value != null && /^[0-9]{1,4}$/.test(value) && int(value) >= 1 && int(value) <= 1000)
                        exe.vertical = int(value) * 0.01;
                    var v:Number = exe.vertical >= 0.01 && exe.vertical <= 10 ? exe.vertical : 0.01;
                    root.srp_slider_option(VERTICAL, texts[0][18], String(Math.min(1000, Math.max(1, Math.floor(v * 100 + 0.5)))));
                }
            };
            var exeClass:Object = domain.getDefinition("SrpExe");
            exeClass.standIn = standIn;
            var box:* = c.getChildByName("_" + LOCKED), vertical:* = c.getChildByName("_" + VERTICAL);
            var main:Function = function():* { return c._slider_mouse_sens; };
            var shown:Function = function(m:Number):Number { return Math.round(m * 0.5625 / 0.01) * 0.01; };
            var visit:Function = function():void {
                c.gotoAndStop(1);
                controls(root, settings, domain, exe.main);
            };
            var apply:Function = function():void {
                require(settings.btn_accept.enabled, "Apply is not enabled");
                click(settings.btn_accept);
                exe.main = main().selectedIndex;
                root.set_values(1, [{id: 0, value: 0}, {id: 1, value: exe.main}]);
            };
            var cancel:Function = function():void {
                click(settings.btn_cancel);
                root.set_value(1, 1, exe.main);
            };
            var start:Function = function(locked:Boolean, v:Number):void {
                if (settings.btn_accept.enabled) cancel();
                settings.visible = true;
                exe.locked = locked;
                exe.vertical = v;
                exe.main = 1.25;
                visit();
            };
            // the tab as the player sees it, and the exe's store
            var state:Function = function():String {
                return (box.selected ? "locked" : "unlocked") + " " + vertical.selectedIndex + (settings.btn_accept.enabled ? ", pending" : "")
                    + (settings.btn_cancel.label == exit ? ", Exit" : ", Cancel") + "; exe " + (exe.locked ? "locked" : "unlocked") + " " + Math.round(exe.vertical * 100) / 100;
            };
            var expect:Function = function(what:String, locked:Boolean, v:Number, pending:Boolean, exeLocked:Boolean, exeV:Number):void {
                var ok:Boolean = box.selected == locked && close(vertical.selectedIndex, v) && settings.btn_accept.enabled == pending
                    && (settings.btn_cancel.label != exit) == pending && vertical.slider.enabled == !locked
                    && exe.locked == exeLocked && Math.abs(exe.vertical - exeV) < 1e-6;
                require(ok, what + ": " + state() + ", not " + (locked ? "locked" : "unlocked") + " " + v + (pending ? ", pending" : "")
                    + "; exe " + (exeLocked ? "locked" : "unlocked") + " " + exeV);
            };
            var exit:String = settings.btn_cancel.label;   // nothing pending here (checkBorders ends so)
            var failed:Array = [];
            var cases:Array = [
                ["first visit, locked", function():void {
                    start(true, 1);
                    expect("shown", true, shown(1.25), false, true, 1);
                }],
                ["toggle the lock, Cancel", function():void {
                    start(true, 1);
                    box.selected = false;
                    expect("unticked", false, shown(1.25), true, true, 1);
                    cancel();
                    expect("Cancel", true, shown(1.25), false, true, 1);
                    visit();
                    expect("a new visit", true, shown(1.25), false, true, 1);
                }],
                ["toggle the lock, Apply", function():void {
                    start(true, 1);
                    box.selected = false;
                    apply();
                    expect("Apply", false, shown(1.25), false, false, shown(1.25));
                    visit();
                    expect("a new visit", false, shown(1.25), false, false, shown(1.25));
                    box.selected = true;
                    expect("the lock again", true, shown(1.25), true, false, shown(1.25));
                }],
                ["unlock, move the vertical slider, Apply", function():void {
                    start(true, 1);
                    box.selected = false;
                    vertical.slider.value = 2;
                    expect("moved", false, 2, true, true, 1);
                    apply();
                    expect("Apply", false, 2, false, false, 2);
                    visit();
                    expect("a new visit", false, 2, false, false, 2);
                    box.selected = true;
                    expect("then the lock", true, shown(1.25), true, false, 2);
                }],
                ["unlocked, move the vertical slider, Cancel", function():void {
                    start(false, 3.1);
                    expect("shown", false, 3.1, false, false, 3.1);
                    vertical.slider.value = 4;
                    expect("moved", false, 4, true, false, 3.1);
                    cancel();
                    expect("Cancel", false, 3.1, false, false, 3.1);
                    visit();
                    expect("a new visit", false, 3.1, false, false, 3.1);
                }],
                ["unlocked, move the vertical slider, Apply", function():void {
                    start(false, 3.1);
                    vertical.slider.value = 4;
                    apply();
                    expect("Apply", false, 4, false, false, 4);
                    visit();
                    expect("a new visit", false, 4, false, false, 4);
                }],
                ["locked, move the main slider, Cancel", function():void {
                    start(true, 1);
                    main().slider.value = 2.5;
                    expect("moved", true, shown(2.5), true, true, 1);
                    cancel();
                    require(close(main().selectedIndex, 1.25), "Cancel: the main slider back at 1.25: " + main().selectedIndex);
                    expect("Cancel", true, shown(1.25), false, true, 1);
                }],
                ["locked, move the main slider, Apply", function():void {
                    start(true, 1);
                    main().slider.value = 2.5;
                    apply();
                    expect("Apply", true, shown(2.5), false, true, 1);
                    visit();
                    expect("a new visit", true, shown(2.5), false, true, 1);
                }],
                ["toggle the lock twice, locked", function():void {
                    start(true, 1);
                    box.selected = false;
                    box.selected = true;
                    expect("back", true, shown(1.25), false, true, 1);
                }],
                ["toggle the lock twice, unlocked", function():void {
                    start(false, 3.1);
                    box.selected = true;
                    expect("ticked", true, shown(1.25), true, false, 3.1);
                    box.selected = false;
                    expect("back", false, 3.1, false, false, 3.1);
                }],
                ["unlock, move the vertical slider, lock again", function():void {
                    start(true, 1);
                    box.selected = false;
                    vertical.slider.value = 4;
                    box.selected = true;
                    expect("locked again: nothing to apply", true, shown(1.25), false, true, 1);
                }],
                ["Cancel with nothing pending is Exit", function():void {
                    start(true, 1);
                    click(settings.btn_cancel);
                    require(!settings.visible, "Exit: Settings closed");
                    root.show_settings(true);
                    expect("opened again", true, shown(1.25), false, true, 1);
                }]];
            for each (var entry:Array in cases)
            {
                try
                {
                    entry[1]();
                    trace("SETTINGS apply-cancel " + entry[0] + ": pass");
                }
                catch (error:Error)
                {
                    failed.push(entry[0]);
                    trace("SETTINGS apply-cancel " + entry[0] + ": FAIL " + error.message);
                }
            }
            if (settings.btn_accept.enabled) cancel();
            settings.visible = true;
            exeClass.standIn = null;
            require(failed.length == 0, "apply-cancel: " + failed.join("; "));
        }

        // The exe's setter of option `i`: records [i, value] and gives the value back.
        private static function setterOf(i:int, given:Array):Function
        {
            return function(value:*):* {
                given.push([i, value]);
                return value;
            };
        }
    }
}
