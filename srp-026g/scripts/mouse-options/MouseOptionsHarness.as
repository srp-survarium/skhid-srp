package
{
    import flash.display.DisplayObject;
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.events.UncaughtErrorEvent;
    import flash.geom.Rectangle;
    import flash.net.URLRequest;
    import flash.system.ApplicationDomain;
    import flash.system.LoaderContext;
    import flash.text.TextField;

    // Settings > Controls with exe patch 112's sliders (docs/notes/mouse-options.md) and the Bindings window's Key
    // hold time, in the rebuilt main menu, the exe stood in for (SrpExe.standIn answers every srp_mouse_* and
    // srp_hold_time call as patch 112 and patch 258 do), at the stage's size with the menu's own scale (MainMenu:
    // 1 at 1080p, 1.33 at 1440p). check.sh drives it with the pointer and the keyboard (xdotool): for each slider
    // the harness prints where its thumb, track and value field are ("MOUSE AT"), check.sh drags the thumb, clicks
    // the track and types a value into the field with Enter, after each bringing the pointer into the stage's top
    // left corner (no press) (x 0-10: the drag, 10-20: the click, 20-30: typed), and the harness checks each time
    // that the value changed (the drag, the click) or is the one typed. Every uncaught error of the menu is
    // printed. Then the layout: the rows' places, every dictionary's tip on one line. Prints "MOUSE ..." lines,
    // "MOUSE SHOT <name>" for check.sh's screenshots, "MOUSE RESULT pass" or "MOUSE RESULT fail: ..." and
    // "MOUSE END". No game or server.
    public class MouseOptionsHarness extends Sprite
    {
        // The sliders in their order on the page: name (the slider's), the value typed, the field's text then.
        private static const SLIDERS:Array = [
            ["_slider_mouse_sens", "2.37", "2.37"], ["_srp_mouse_vertical", "1.11", "1.11"],
            ["_srp_mouse_aim", "0.66", "x0.66"], ["_srp_mouse_scope", "1.5", "x1.50"],
            ["_srp_mouse_accel", "0.07", "0.07"], ["_srp_mouse_accel_start", "4.5", "4.5"],
            ["_srp_mouse_accel_limit", "3.25", "x3.25"]];
        private static const HOLD:Array = ["_srp_hold_time", "0.65", "0.65"];
        private static const WINDOW:String = "_srp_keys_window";
        // check.sh's texts, a row a dictionary: aim, scope, acceleration, its start, its limit, the tip, the vertical
        // one, the lock, the hold time, the Bindings button.
        private static const AIM:int = 0, SCOPE:int = 1, ACCEL:int = 2, START:int = 3, LIMIT:int = 4, HINT:int = 5,
            VERTICAL:int = 6, LOCK:int = 7, HOLD_LABEL:int = 8, BINDINGS:int = 9;

        private var loader:Loader = new Loader();
        private var frames:int = 0;
        private var texts:Array;
        private var language:Array;
        private var rows:Array;
        private var failed:Boolean = false;
        private var errors:int = 0;
        // The exe's saved values, by setting (hundredths, or "1"/"0").
        private var saved:Object = {srp_mouse_vertical_locked: "1", srp_mouse_vertical: "100", srp_mouse_aim: "100",
            srp_mouse_scope: "100", srp_mouse_accel: "0", srp_mouse_accel_start: "0", srp_mouse_accel_limit: "200",
            srp_hold_time: "40"};
        // The sliders being driven (SLIDERS, then HOLD) and where check.sh is with the one at `at`.
        private var queue:Array = [];
        private var at:int = 0;
        private var before:Number = NaN;
        private var after:Function = null;

        public function MouseOptionsHarness()
        {
            loader.contentLoaderInfo.addEventListener(Event.INIT, function(e:Event):void {
                addEventListener(Event.ENTER_FRAME, tick);
            });
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
                function(e:UncaughtErrorEvent):void {
                    e.preventDefault();
                    ++errors;
                    var error:Error = e.error as Error;
                    trace("MOUSE ERROR " + (error != null ? error.getStackTrace() : String(e.error)));
                });
            // what the menu stands over in the game (the lobby's scene): a plain dark ground
            graphics.beginFill(0x2C2E30);
            graphics.drawRect(0, 0, 4096, 4096);
            graphics.endFill();
            addChild(loader);
            loader.load(new URLRequest("main_menu.swf"), new LoaderContext(false, new ApplicationDomain()));
        }

        private function get menu():* { return loader.content; }
        private function get settings():* { return menu.settings_window; }
        private function get content():* { return settings.settings_content; }
        private function get window():* { return settings.getChildByName(WINDOW); }

        private function domainClass(name:String):Class
        {
            return loader.contentLoaderInfo.applicationDomain.getDefinition(name) as Class;
        }

        private function require(value:Boolean, message:String):void
        {
            if (!value) throw new Error(message);
        }

        private function fail(message:String):void
        {
            failed = true;
            trace("MOUSE RESULT fail: " + message);
        }

        private function tick(e:Event):void
        {
            if (++frames != 10) return;
            removeEventListener(Event.ENTER_FRAME, tick);
            try
            {
                setUp();
            }
            catch (error:Error)
            {
                fail("set-up: " + error.getStackTrace());
                end();
                return;
            }
            later(30, function():void {
                report("controls");
                queue = SLIDERS.slice();
                addEventListener(Event.ENTER_FRAME, watchMarks);
                next();
            });
        }

        private function later(count:int, f:Function):void
        {
            var left:int = count;
            var each:Function = function(e:Event):void {
                if (--left > 0) return;
                removeEventListener(Event.ENTER_FRAME, each);
                try
                {
                    f();
                }
                catch (error:Error)
                {
                    fail(error.getStackTrace());
                    end();
                }
            };
            addEventListener(Event.ENTER_FRAME, each);
        }

        // The stand-in exe: patch 112's and patch 258's answers, each setting its argument first.
        private function exe(name:String, value:String):void
        {
            var t:Array = language;
            var sliders:Object = {
                srp_mouse_aim: [t[AIM], "10", "400", "100"], srp_mouse_scope: [t[SCOPE], "10", "400", "100"],
                srp_mouse_accel: [t[ACCEL], "0", "20", "0", t[HINT]], srp_mouse_accel_start: [t[START], "0", "2000", "0"],
                srp_mouse_accel_limit: [t[LIMIT], "100", "400", "200"], srp_hold_time: [t[HOLD_LABEL], "20", "100", "40"]};
            if (value != null && saved[name] !== undefined)
            {
                saved[name] = value;
            }
            if (name == "srp_mouse_vertical_locked")
            {
                menu.srp_check_option(name, t[LOCK], saved[name]);
            }
            else if (name == "srp_mouse_vertical")
            {
                menu.srp_slider_option(name, t[VERTICAL], saved[name]);
            }
            else if (sliders[name] != null)
            {
                var s:Array = sliders[name];
                menu.srp_slider_option.apply(null, [name, s[0], saved[name]].concat(s.slice(1)));
            }
            else if (name == "srp_keys")
            {
                menu.srp_keys("");
            }
        }

        private function setUp():void
        {
            texts = JSON.parse(loaderInfo.parameters.texts) as Array;
            rows = JSON.parse(loaderInfo.parameters.rows) as Array;
            language = texts[int(loaderInfo.parameters.language || 0)];
            Object(domainClass("SrpExe")).standIn = exe;
            menu.set_labels([{name: "gameplay_options_type", label: "Gameplay"}, {name: "controllers_options_type", label: "Controls"},
                {name: "video_options_type", label: "Graphics"}, {name: "sound_options_type", label: "Audio"},
                {name: "settings_label", label: "Settings"}, {name: "button_apply", label: "Apply"},
                {name: "button_exit", label: "Exit"}, {name: "button_cancel", label: "Cancel"}, {name: "button_ok", label: "OK"},
                {name: "s_game", label: "Game:"}, {name: "s_lobby", label: "Lobby:"}, {name: "s_chat_keys", label: "Chat:"},
                {name: "button_default_controls", label: "Default settings"}, {name: "bind_text", label: "Press a key for"}]);
            menu.set_keybindings(rows);
            menu.show_settings(true);
            settings.selectIndex(1);
            menu.set_settings(1, [{label: "Invert mouse"}, {label: "Mouse sensitivity",
                dataProvider: {minimum: 0.01, maximum: 10, snapInterval: 0.05}},
                {label: "Default settings"}, {label: ""}, {label: ""}, {label: ""}]);
            menu.set_values(1, [{id: 0, value: 0}, {id: 1, value: 1.25}]);
            var hud:Array = ["HUD:"];
            while (hud.length < 15) hud.push("");
            menu.srp_hud_texts.apply(null, hud.concat([language[BINDINGS], "Movement", "Combat", "Items", "Talk", "Interface"]));
            // the menu's own scale and centre (MainMenu.onStageResize and its layout: 1 at 1080p and below)
            var w:Number = stage.stageWidth, h:Number = stage.stageHeight;
            var factor:Number = Math.max(1, w / h < 1.85 ? w / 1920 : h / 1080);
            menu.scaleX = menu.scaleY = factor;
            settings.x = Math.round((w / factor - 650) / 2);
            settings.y = Math.round((h / factor - 565) / 2);
            // the vertical slider its own (unlocked), to be driven
            content.getChildByName("_srp_mouse_vertical_locked").selected = false;
        }

        private function slider(name:String):*
        {
            var found:* = content.getChildByName(name);
            if (found == null && window != null)
            {
                found = window.getChildByName(WINDOW + "_panel").getChildByName(name);
            }
            return found;
        }

        // The next slider: where its parts are on the stage, for check.sh's pointer.
        private function next():void
        {
            if (at >= queue.length)
            {
                if (queue[0] == HOLD)
                {
                    layout();
                    return;
                }
                report("controls-driven");
                later(90, openWindow);
                return;
            }
            var entry:Array = queue[at];
            var s:* = slider(entry[0]);
            require(s != null && s.visible, entry[0] + " shown");
            var thumb:Rectangle = s.slider.thumb.getBounds(stage);
            var track:Rectangle = s.slider.track.getBounds(stage);
            var field:Rectangle = s.textFieldValue.getBounds(stage);
            before = s.selectedIndex;
            trace("MOUSE AT " + entry[0] + " " + [Math.round(thumb.x + thumb.width / 2), Math.round(thumb.y + thumb.height / 2),
                Math.round(track.x + 4), Math.round(track.right - 4), Math.round(track.y + track.height / 2),
                Math.round(field.x + field.width / 2), Math.round(field.y + field.height / 2)].join(" ") + " " + entry[1]);
        }

        // check.sh's marks, the pointer brought into the stage's top left corner (no press: nothing under it
        // is touched): x 0-10 after the drag, 10-20 after the track's click, 20-30 after the typed value and Enter.
        private var inMark:Boolean = false;

        private function watchMarks(event:Event):void
        {
            var now:Boolean = stage.mouseY <= 10 && stage.mouseX < 30;
            if (now && !inMark) onMark(int(stage.mouseX / 10));
            inMark = now;
        }

        private function onMark(mark:int):void
        {
            var entry:Array = queue[at];
            var s:* = slider(entry[0]);
            var value:Number = s.selectedIndex;
            var text:String = s.textFieldValue.text;
            var what:String = mark == 0 ? "drag" : mark == 1 ? "track click" : "typed";
            trace("MOUSE " + entry[0] + " " + what + ": " + before + " -> " + value + " (" + text + ")");
            if (mark == 2)
            {
                if (text != entry[2]) fail(entry[0] + ": typed " + entry[1] + ", shows " + text);
                ++at;
                next();
            }
            else
            {
                if (value == before) fail(entry[0] + ": the " + what + " left it at " + value);
                before = value;
            }
        }

        private function report(shot:String):void
        {
            var c:* = content;
            var lines:Array = [];
            for each (var entry:Array in SLIDERS)
            {
                var s:* = c.getChildByName(entry[0]);
                if (s == null) continue;
                var b:Rectangle = s.getBounds(c);
                var f:Rectangle = s.textFieldValue.getBounds(c);
                var k:Rectangle = s.slider.track.getBounds(c);
                lines.push(entry[0] + " y " + s.y + " (" + Math.round(b.top) + ".." + Math.round(b.bottom) + ") track "
                    + Math.round(k.left) + ".." + Math.round(k.right) + " field " + Math.round(f.left) + ".." + Math.round(f.right)
                    + " alpha " + s.alpha + " enabled " + s.slider.enabled);
            }
            for each (var name:String in ["_setter_inverse_mouse", "_srp_keys_button", "button_default_controls", "keysLobby"])
            {
                var o:* = c.getChildByName(name);
                if (o != null)
                {
                    var r:Rectangle = o.getBounds(c);
                    lines.push(name + " " + Math.round(r.left) + "," + Math.round(r.top) + ".." + Math.round(r.right) + ","
                        + Math.round(r.bottom));
                }
            }
            trace("MOUSE LAYOUT " + shot + ": " + lines.join("; "));
            if (errors > 0) fail(errors + " uncaught errors of the menu");
            trace("MOUSE SHOT " + shot);
        }

        private function openWindow():void
        {
            var button:* = content.getChildByName("_srp_keys_button");
            require(button != null && button.visible, "the Bindings button shown");
            button.dispatchEvent(new (domainClass("scaleform.clik.events.ButtonEvent"))("buttonClick"));
            later(20, function():void {
                require(window.visible, "the Bindings window open");
                var hold:* = slider(HOLD[0]);
                require(hold != null && hold.visible, "Key hold time in the window");
                var panel:* = window.getChildByName(WINDOW + "_panel");
                var r:Rectangle = hold.getBounds(panel);
                trace("MOUSE LAYOUT bindings: hold " + Math.round(r.left) + "," + Math.round(r.top) + ".." + Math.round(r.right)
                    + "," + Math.round(r.bottom) + " in the panel " + Math.round(panel.width / panel.scaleX) + " x "
                    + Math.round(panel.height / panel.scaleY));
                trace("MOUSE SHOT bindings");
                queue = [HOLD];
                at = 0;
                next();
            });
        }

        // Every dictionary: each slider's label inside its column (the left one to its divider, 297; the right
        // one to the window's edge, 640) and inside its own field; the heading's tip its text, one line.
        private function layout():void
        {
            trace("MOUSE SHOT bindings-driven");
            window.close();
            later(10, function():void {
                var names:Array = ["srp_mouse_aim", "srp_mouse_scope", "srp_mouse_accel", "srp_mouse_accel_start",
                    "srp_mouse_accel_limit"];
                for (var i:int = 0; i < texts.length; i++)
                {
                    language = texts[i];
                    for each (var name:String in names)
                    {
                        exe(name, null);
                    }
                    for each (var entry:Array in SLIDERS.slice(2))
                    {
                        var s:* = content.getChildByName(entry[0]);
                        var label:TextField = s.textField;
                        var edge:Number = s.x < 297 ? 297 : 640;
                        if (s.x + label.x + label.textWidth > edge || label.textWidth + 4 > label.width)
                        {
                            fail("dictionary " + i + ": \"" + label.text + "\" runs out of its place (" + Math.round(label.textWidth)
                                + " in " + Math.round(label.width) + ")");
                        }
                    }
                    var tip:* = content.getChildByName("_srp_mouse_accel_tip");
                    if (tip == null || tip.tipData == null || tip.tipData.name != language[HINT])
                    {
                        fail("dictionary " + i + ": the heading's tip is not the exe's: " + (tip && tip.tipData ? tip.tipData.name : null));
                    }
                }
                language = texts[int(loaderInfo.parameters.language || 0)];
                for each (var again:String in names)
                {
                    exe(again, null);
                }
                trace("MOUSE languages: " + texts.length + " dictionaries");
                end();
            });
        }

        private function end():void
        {
            if (!failed) trace("MOUSE RESULT pass");
            trace("MOUSE END");
        }
    }
}
