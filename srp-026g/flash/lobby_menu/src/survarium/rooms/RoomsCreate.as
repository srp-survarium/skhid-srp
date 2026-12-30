package survarium.rooms
{
    import flash.display.Bitmap;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.player.LocalPlayerProfile;
    import survarium.player.ReasonsTip;
    import survarium.constants.GameMode;
    import survarium.constants.RoomCode;
    import survarium.data.LocalizationData;

    // Making a room. Left: the bots (none, or a team size they fill), the
    // PIN, the modes. Right: the maps, a row each, a small picture a weather
    // under the weathers' heads. A map none of the chosen modes is played on
    // is grey and not counted. It opens as the player's last room made by
    // hand, which the server keeps (`S1;F`) and the window has had since the
    // lobby came up (RoomsWindow._form: opened filled, nothing applied after
    // it is drawn); the defaults until then.
    public class RoomsCreate
    {
        private static const FORM_W:Number = 420;
        private static const MARGIN:Number = 14;
        private static const FORM_ROW_W:Number = FORM_W - 2 * MARGIN;
        // What the boxes drawn here fill of it, to end where the game's buttons are seen to: those
        // draw 2 less than they are wide.
        private static const BOXES_W:Number = FORM_ROW_W - 2;
        // The left side's parts, each a head over its rows: the first head's middle, from a part's
        // foot to the next head's, and from a head's middle to its rows (more under a head with
        // buttons).
        private static const FORM_TOP:Number = 61;
        private static const PART_GAP:Number = 28;
        private static const UNDER_HEAD:Number = 13;
        private static const UNDER_BUTTONS:Number = 24;
        private static const CHOICE_H:int = 32;
        // A mode's row, and what of it takes the press.
        private static const MODE_H:int = 28;
        private static const MODE_PRESS_H:int = 26;
        // The maps' rows: a small picture a weather, wider than high.
        private static const PIC_W:int = 104;
        private static const PIC_H:int = 46;
        private static const PIC_GAP:int = 8;
        // The "Only" of a mode's row and of a map's.
        private static const ONLY_W:int = 50;
        private static const ONLY_H:int = 22;
        // A map's row at the least: the list's height is shared out, so that no row is cut.
        private static const ROW_LEAST:int = 50;
        // The middle of the row over the maps (how many, All, None), and a weather's head.
        private static const MAPS_TOP:Number = 70;
        private static const WEATHER_H:int = 24;
        // The columns of the weathers (RoomsText's numbers): day, evening, rain. The hour before
        // the rain (5) has the rain's place: no map has both.
        private static const COLUMNS:Array = [1, 3, 2];
        private static const VERSION_X:int = 122;
        private static const VERSION_W:int = 220;
        private static const VERSION_H:int = 24;
        // The version's row, under Free for all's.
        private static const VERSION_ROW_H:int = 30;
        private static const RAIN:int = 2;
        private static const BEFORE_RAIN:int = 5;
        // A vote's cards.
        private static const VOTE_CARDS:int = 4;
        // A free-for-all's version: dealt by the server.
        private static const ANY_VERSION:int = 0;

        private var win:RoomsWindow;
        private var look:RoomsLook;
        // The pool's tiles out (by "level_weather") and the modes out.
        private var _off:Object = {};
        private var _modesOff:Object = {};
        // What the create on its way makes (`kept`): the window's start
        // once its room is made (`made`, Back pressed meanwhile too); none
        // once it is refused or Play chosen instead (`notMade`).
        private var _making:Object = null;
        internal var _makePin:TextField;
        // What was typed in it, kept across redraws (a tile clicked, a mode).
        internal var _makePinText:String = "";
        // The players and bots a team the bots fill it up to, one of the sizes the server offers
        // (RoomsWindow._botSizes); NO_BOTS for a room of players alone. With bots only the maps
        // and modes they play are offered, the others greyed; what is ticked of those stays
        // ticked, and counts again without bots.
        private static const NO_BOTS:int = 0;
        // Or no bots' size at all: a mission's room, offered when the server has missions; the
        // form is then its PIN alone and the missions to choose from in the maps' place.
        private static const MISSION:int = -1;
        // The chosen mission's map; 0: the first offered.
        private var _missionMap:int = 0;
        private static const MISSION_H:int = PIC_H + 12;
        private var _botSize:int = NO_BOTS;
        // Opened before the pool: its bots are chosen once it is in (`poolCame`).
        private var _waitsPool:Boolean = false;
        // The version every free-for-all of the room is played in (its lobby mode), with bots.
        private var _version:int = ANY_VERSION;
        // Its list: open until a version is chosen or a press outside it (`onAnyPress`).
        private var _versionsOpen:Boolean = false;
        private var _versionsBox:Sprite;
        private var _versionsList:Sprite;
        // The match starts as soon as the room on its way is made.
        private var _playAtOnce:Boolean = false;
        private var _makeButtons:Array = [];
        private var _missing:TextField;

        public function RoomsCreate(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        internal function onNew(e:Event):void
        {
            // The maintenance rule: no room made (the server's; presets.md).
            if (!LocalPlayerProfile.mayCreate())
                return;
            open();
            start(win._form);
            win.render();
        }

        // New room for a match against bots (RoomsWindow.newRoomWithBots): as the last room when it
        // had bots, else the defaults, which have them.
        internal function onNewWithBots():void
        {
            if (!LocalPlayerProfile.mayCreate())
                return;
            open();
            start(win._form != null && win._form.botSize != NO_BOTS ? win._form : null);
            win.render();
        }

        private function open():void
        {
            win._openedByPlayAt = 0;
            showVersions(false);
            win._view = "create";
            win._code = RoomCode.NONE;
            look._scrollPx = 0;
            // The window asks for the pool by itself (RoomsWindow.askPool).
            _waitsPool = !win.poolIn();
            // The window asks for the pool by itself (RoomsWindow.askPool).
            win.askMissions();
        }

        // The window's start: the settings of the player's last room made
        // by hand (`form`, RoomsWindow._form), its PIN pretyped, or the
        // defaults while the window has none: bots at the server's first
        // size, every mode, the pool without the experimental maps, no PIN.
        private function start(form:Object):void
        {
            if (form == null)
            {
                _modesOff = {};
                _makePinText = "";
                _botSize = win.botSize();
                _version = ANY_VERSION;
                defaultPool();
                return;
            }
            _botSize = form.botSize;
            _version = form.version;
            _off = copy(form.off);
            _modesOff = copy(form.modesOff);
            _makePinText = form.pin;
        }

        private static function copy(set:Object):Object
        {
            var out:Object = {};
            for (var key:String in set)
                out[key] = set[key];
            return out;
        }

        // `S1;F` as the window keeps it (RoomsWindow._form), read against
        // the pool: the modes out, and a tile out unless an entry of it is
        // in (`bits`: entry `index` by bit `index % BITS_PER_CHUNK` of chunk
        // `index / BITS_PER_CHUNK`); its PIN, "" unless of 4 digits; its
        // bots and its free-for-all's version, none from an older server. No
        // last room (`saved` 0): the defaults, with bots.
        internal function formOf(head:Array, bits:Array):Object
        {
            var pin:String = head.length > 8 ? String(head[8]) : "";
            if (!/^[0-9]{4}$/.test(pin))
                pin = "";
            var modesOff:Object = {};
            if (head.length > 7 && head[7] != "")
            {
                var modes:Array = String(head[7]).split(",");
                for (var m:int = 0; m < modes.length; m++)
                    modesOff[String(int(modes[m]))] = true;
            }
            var on:Object = {};
            var i:int;
            for (i = 0; i < win._pool.length; i++)
            {
                var p:Object = win._pool[i];
                if (RoomsWire.bitIn(bits, p.index))
                    on[p.level + "_" + p.weather] = true;
            }
            var off:Object = {};
            for (i = 0; i < win._pool.length; i++)
            {
                var key:String = win._pool[i].level + "_" + win._pool[i].weather;
                if (on[key] != true)
                    off[key] = true;
            }
            var size:int = head.length > 9 ? int(head[9]) : NO_BOTS;
            if (head[2] != "1" || (size != NO_BOTS && win.botSizes().indexOf(size) < 0))
                size = win.botSize();
            var version:int = ANY_VERSION;
            for each (var known:Object in versions())
                if (head.length > 10 && known.mode == int(head[10]))
                    version = known.mode;
            return {"modesOff": modesOff, "off": off, "pin": pin, "botSize": size, "version": version};
        }

        // What the server keeps of the room being made (room_settings::
        // of_room), as `formOf` reads it back: a tile in when an entry of it
        // is in the pool made, a mode in when an entry of it is; its PIN.
        private function kept(pin:String):Object
        {
            var tileIn:Object = {};
            var modeIn:Object = {};
            var i:int;
            for (i = 0; i < win._pool.length; i++)
            {
                var p:Object = win._pool[i];
                if (!chosen(p))
                    continue;
                tileIn[p.level + "_" + p.weather] = true;
                modeIn[String(p.mode)] = true;
            }
            var off:Object = {};
            var modesOff:Object = {};
            for (i = 0; i < win._pool.length; i++)
            {
                var e:Object = win._pool[i];
                var key:String = e.level + "_" + e.weather;
                if (tileIn[key] != true)
                    off[key] = true;
                if (modeIn[String(e.mode)] != true)
                    modesOff[String(e.mode)] = true;
            }
            return {"modesOff": modesOff, "off": off, "pin": pin, "botSize": _botSize, "version": roomVersion()};
        }

        // RoomsWindow: a room new to us, ours, came while a create was on
        // its way. The server keeps the settings it was made with (room_remember):
        // the window's next start, kept with them.
        internal function made():void
        {
            if (_making != null)
                win._form = _making;
            _making = null;
            if (_playAtOnce)
                win.ask(RoomsWire.START, 1);
            _playAtOnce = false;
        }

        // RoomsWindow: the create was refused (a code), or Play chosen
        // instead: nothing was kept.
        internal function notMade():void
        {
            _making = null;
            _playAtOnce = false;
        }

        private function onBack(e:Event):void
        {
            win._view = "list";
            win._code = RoomCode.NONE;
            look._scrollPx = 0;
            win.render();
        }

        internal function render():void
        {
            // The maps last: with the foot drawn after them the game gave them no press (rooms.md, "Presses").
            renderFoot();
            renderForm();
            if (_botSize == MISSION)
                renderMissions();
            else
                renderMaps();
        }

        // The left side: the bots, the PIN, the modes. All of it starts at one x.
        private function renderForm():void
        {
            var foot:Number = renderBots(FORM_TOP);
            foot = renderPin(foot + PART_GAP);
            if (_botSize != MISSION)
                renderModes(foot + PART_GAP);
        }

        // Each part is given its head's middle and returns its foot.
        private function renderBots(head:Number):Number
        {
            caption("st_srp_rooms_bots_head", head);
            var top:Number = head + UNDER_HEAD;
            var sizes:Array = [NO_BOTS].concat(win.botSizes());
            if (win._missions.length > 0 || _botSize == MISSION)
                sizes.push(MISSION);
            var gap:int = 6;
            var w:int = int((BOXES_W - gap * (sizes.length - 1)) / sizes.length);
            var labels:Array = [];
            for (var i:int = 0; i < sizes.length; i++)
                labels.push(choice(MARGIN + i * (w + gap), top, w, botsName(sizes[i]), sizes[i] == _botSize, "bots:" + sizes[i], onBots));
            RoomsLook.fitAlike(labels, 11, CHOICE_H / 2);
            return top + CHOICE_H;
        }

        private function renderPin(head:Number):Number
        {
            caption("st_srp_rooms_pin", head);
            var middle:Number = head + UNDER_HEAD + RoomsLook.INPUT_H / 2;
            _makePin = look.input(look._content, MARGIN, middle, _makePinText);
            _makePin.addEventListener(Event.CHANGE, onPinChange, false, 0, true);
            // With bots the PIN may stay empty.
            var x:Number = RoomsLook.INPUT_W + 12;
            RoomsLook.fitName(look.rowText(look._content, "", MARGIN + x, middle, FORM_ROW_W - x, 14, RoomsLook.GREY),
                win.say(needsPin() ? "st_srp_rooms_pin_hint" : "st_srp_rooms_pin_hint_bots"), "");
            return middle + RoomsLook.INPUT_H / 2;
        }

        private function renderModes(head:Number):void
        {
            caption("st_srp_rooms_modes", head);
            allAndNone(MARGIN + FORM_ROW_W, head, "modes", onAllModes);
            var y:Number = head + UNDER_BUTTONS;
            var versionsY:Number = 0;
            var offered:Array = poolModes();
            for (var m:int = 0; m < offered.length; m++)
            {
                modeRow(offered[m], y);
                y += MODE_H;
                if (offered[m] == GameMode.FREE_FOR_ALL && _botSize != NO_BOTS && modeOn(offered[m]))
                {
                    versionRow(y);
                    versionsY = y;
                    y += VERSION_ROW_H;
                }
            }
            if (_versionsOpen && versionsY > 0)
                versionsList(versionsY);
        }

        private function caption(key:String, middle:Number, x:Number = MARGIN - 2, w:Number = 180):void
        {
            look.rowText(look._content, win.say(key).toUpperCase(), x, middle, w, 12, RoomsLook.DIM);
        }

        // The game's buttons All and None on a row, up to `right`: named "<what>:all" and "<what>:none".
        private function allAndNone(right:Number, middle:Number, what:String, act:Function):void
        {
            var w:int = 84;
            var y:Number = middle - RoomsLook.BUTTON_H / 2;
            var both:Array = [look.button(look._content, win.say("st_srp_rooms_all"), right - 2 * w - 6, y, w, act, true),
                look.button(look._content, win.say("st_srp_rooms_nothing"), right - w, y, w, act, false)];
            both[0].name = what + ":all";
            both[1].name = what + ":none";
            // Off until the pool is in (it comes whole, RoomsWindow.takePool): nothing to take yet.
            both[0].enabled = both[1].enabled = win.poolIn();
        }

        private function botsName(size:int):String
        {
            return size == NO_BOTS ? win.say("st_srp_rooms_bots_none")
                : size == MISSION ? win.say("st_srp_rooms_mission") : RoomsText.teamSize(size);
        }

        // One of several, one always chosen: the chosen one in the gold of the header's tabs and
        // the list's chosen row.
        private function choice(x:Number, y:Number, w:int, label:String, on:Boolean, name:String, act:Function):TextField
        {
            var box:Sprite = framed(x, y, w, CHOICE_H, on ? RoomsLook.GOLD : 0x3A4854, on ? 0x3C2C10 : 0x0F151A);
            var field:TextField = look.rowText(box, label, 2, CHOICE_H / 2, w - 4, 16, on ? 0xFFFFFF : RoomsLook.GREY, "center");
            pressed(box, name, act);
            look._content.addChild(box);
            return field;
        }

        // A mode: its box and name, what a free-for-all with bots counts, and "Only" at the row's
        // end. One the bots do not play is greyed in its place.
        private function modeRow(mode:int, y:Number):void
        {
            var usable:Boolean = modeUsable(mode);
            var middle:int = MODE_PRESS_H / 2;
            var row:Sprite = new Sprite();
            row.x = MARGIN;
            row.y = y;
            row.graphics.beginFill(0x000000, 0.01);
            row.graphics.drawRect(0, 0, FORM_ROW_W - 60, MODE_PRESS_H);
            row.graphics.endFill();
            row.addChild(look.box(modeOn(mode), middle));
            var name:TextField = look.rowText(row, win.modeName(mode), 28, middle, FORM_ROW_W - 84, 16, RoomsLook.LIGHT, "left", 14);
            if (mode == GameMode.FREE_FOR_ALL && usable && _botSize != NO_BOTS)
                look.textBeside(name, LocalizationData.format("st_srp_pvb_players", win._ffaPlayers), 28 + name.textWidth + 14, 140, 14, RoomsLook.GREY);
            look._content.addChild(row);
            if (!usable)
            {
                row.alpha = 0.35;
                return;
            }
            pressed(row, "mode:" + mode, onMode);
            var only:Sprite = onlyButton(MARGIN + BOXES_W - ONLY_W, y + middle, "only:" + mode, onOnlyMode);
            ReasonsTip.beside(only, ONLY_W, ONLY_H, win.say("st_srp_rooms_only_tip"));
            only.mouseChildren = true;
            look._content.addChild(only);
        }

        // "Only": a row's mode, or its map, and none of the others.
        private function onlyButton(x:Number, middle:Number, name:String, act:Function):Sprite
        {
            var only:Sprite = framed(x, middle - ONLY_H / 2, ONLY_W, ONLY_H, 0x3A4854, 0x0F151A);
            look.rowText(only, win.say("st_srp_rooms_only"), 1, ONLY_H / 2, ONLY_W - 2, 13, RoomsLook.GREY, "center", 10);
            pressed(only, name, act);
            return only;
        }

        // The version the room's free-for-alls are made in: a room without any has none.
        private function roomVersion():int
        {
            return _botSize != NO_BOTS && modeOn(GameMode.FREE_FOR_ALL) ? _version : ANY_VERSION;
        }

        // The versions a free-for-all may be played in, each {mode, name}: any, then Modes' own
        // (the roulettes of the three gear bands are one, named by the last of them as the server
        // names it).
        private function versions():Array
        {
            var all:Array = [{"mode": ANY_VERSION, "name": win.say("st_srp_rooms_version_any")}];
            for each (var row:Object in Modes.MODES)
            {
                if (row.sides != RoomsText.OWN)
                    continue;
                if (win.modeName(row.mode) == all[all.length - 1].name)
                    all.pop();
                all.push({"mode": row.mode, "name": win.modeName(row.mode)});
            }
            return all;
        }

        // The free-for-all's version, under its row: what is chosen, a press opens the list.
        private function versionRow(y:Number):void
        {
            look.rowText(look._content, win.say("st_srp_rooms_version"), MARGIN + 28, y + 1 + VERSION_H / 2, VERSION_X - MARGIN - 32, 14, RoomsLook.GREY);
            var chosen:String = "";
            for each (var version:Object in versions())
                if (version.mode == _version)
                    chosen = version.name;
            var box:Sprite = framed(VERSION_X, y + 1, VERSION_W, VERSION_H, 0x3A4854, 0x070A0D);
            look.rowText(box, chosen, 6, VERSION_H / 2, VERSION_W - 26, 14, RoomsLook.LIGHT, "left", 12);
            box.graphics.lineStyle();
            box.graphics.beginFill(RoomsLook.GREY, 1);
            box.graphics.moveTo(VERSION_W - 18, 9);
            box.graphics.lineTo(VERSION_W - 8, 9);
            box.graphics.lineTo(VERSION_W - 13, 15);
            box.graphics.endFill();
            pressed(box, "versions:open", onVersions);
            look._content.addChild(box);
            _versionsBox = box;
        }

        // Its list, open: over the rows above, as the box is near the window's bottom.
        private function versionsList(y:Number):void
        {
            var all:Array = versions();
            var list:Sprite = framed(VERSION_X, y + 1 - all.length * VERSION_H, VERSION_W, all.length * VERSION_H, 0x3A4854, 0x070A0D);
            for (var i:int = 0; i < all.length; i++)
            {
                var on:Boolean = all[i].mode == _version;
                var row:Sprite = new Sprite();
                row.y = i * VERSION_H;
                row.graphics.beginFill(on ? 0x3C2C10 : 0x000000, on ? 1 : 0.01);
                row.graphics.drawRect(1, 1, VERSION_W - 1, VERSION_H - 1);
                row.graphics.endFill();
                // Of the row as filled, a unit in from the list's frame.
                look.rowText(row, all[i].name, 6, (1 + VERSION_H) / 2, VERSION_W - 12, 14, on ? 0xFFFFFF : RoomsLook.LIGHT, "left", 12);
                pressed(row, "version:" + all[i].mode, onVersion);
                list.addChild(row);
            }
            look._content.addChild(list);
            _versionsList = list;
        }

        private static function framed(x:Number, y:Number, w:int, h:int, edge:uint, fill:uint):Sprite
        {
            var box:Sprite = new Sprite();
            box.x = x;
            box.y = y;
            box.graphics.lineStyle(1, edge);
            box.graphics.beginFill(fill, 1);
            box.graphics.drawRect(0, 0, w, h);
            box.graphics.endFill();
            return box;
        }

        private function onVersions(what:String):void
        {
            showVersions(!_versionsOpen);
            win.render();
        }

        private function onVersion(mode:String):void
        {
            _version = int(mode);
            showVersions(false);
            win.render();
        }

        // Opened or closed at the next render; while open the stage's presses are heard, before
        // what is pressed acts.
        private function showVersions(open:Boolean):void
        {
            _versionsOpen = open;
            if (win.stage == null)
                return;
            if (open)
                win.stage.addEventListener(MouseEvent.MOUSE_DOWN, onAnyPress, true);
            else
                win.stage.removeEventListener(MouseEvent.MOUSE_DOWN, onAnyPress, true);
        }

        // A press outside the open list and its box closes it, and goes on to what it is on: the
        // list alone is taken away, as a render would take the control being pressed too.
        private function onAnyPress(e:MouseEvent):void
        {
            var pressed:DisplayObject = look.presses.controlOf(e);
            if (pressed != null && (pressed == _versionsBox || _versionsList.contains(pressed)))
                return;
            if (_versionsList.parent != null)
                _versionsList.parent.removeChild(_versionsList);
            showVersions(false);
        }

        // A drawn control: named, and `act(what)` on a press, `what` its name after the colon.
        private function pressed(control:Sprite, name:String, act:Function):void
        {
            var what:String = name.substr(name.indexOf(":") + 1);
            control.name = name;
            look.presses.add(control, function(at:Sprite):void
            {
                RoomsLook.clickSound();
                act(what);
            });
        }

        private function onBots(size:String):void
        {
            _botSize = int(size);
            win.render();
        }

        private function onMode(mode:String):void
        {
            _modesOff[mode] = _modesOff[mode] != true;
            win.render();
        }

        private function onOnlyMode(mode:String):void
        {
            var modes:Array = poolModes();
            for (var m:int = 0; m < modes.length; m++)
                _modesOff[String(modes[m])] = String(modes[m]) != mode;
            win.render();
        }

        private function onAllModes(e:Event):void
        {
            var modes:Array = poolModes();
            for (var m:int = 0; m < modes.length; m++)
                _modesOff[String(modes[m])] = e.currentTarget.data != true;
            win.render();
        }

        // Back, Create, and with bots Play now: the room made and its match started at once.
        // What is still missing beside them.
        private function renderFoot():void
        {
            var buttons:Array = [[win.say("st_srp_rooms_back"), onBack, null], [win.say("st_srp_rooms_create"), onCreate, false]];
            // Play now for a match with bots; a mission's room is made and then started in it.
            if (_botSize != NO_BOTS && _botSize != MISSION)
                buttons.push([win.say("st_srp_rooms_play_now"), onCreate, true]);
            var made:Array = look.footer(buttons);
            _makeButtons = made.slice(1);
            var last:* = made[made.length - 1];
            _missing = look.text(look._content, "", last.x + last.width + 18, 0, look._w - last.x - last.width - 18 - MARGIN, 15,
                win.poolIn() ? RoomsLook.REFUSED : RoomsLook.GREY);
            showMissing();
        }

        private function showMissing():void
        {
            var key:String = missing();
            for each (var b:* in _makeButtons)
                b.enabled = key == null;
            if (_missing == null)
                return;
            // One line, or two smaller ones for a long reason of the server's.
            // A pool refused though maps are ticked: none of them has the version.
            var refused:String = win._code == RoomCode.BAD && roomVersion() != ANY_VERSION
                ? win.say("st_srp_rooms_version_no_map") : win.refusal();
            RoomsLook.fitLines(_missing, key == null ? refused : win.say(key), 13, look._h - RoomsLook.FOOT_H + RoomsLook.FOOT_MIDDLE);
        }

        // What a room still needs, a text's key; null for nothing.
        private function missing():String
        {
            if (_botSize == MISSION)
                return chosenMission() == null ? "st_srp_pvb_checking" : pinMissing();
            // No list of maps yet: nothing to choose, and nothing wrong.
            if (!win.poolIn())
                return "st_srp_pvb_checking";
            var modes:Array = poolModes();
            var any:Boolean = false;
            for (var m:int = 0; m < modes.length; m++)
                if (modeOn(modes[m]))
                    any = true;
            if (!any)
                return "st_srp_rooms_need_mode";
            if (!poolChosen())
                return "st_srp_rooms_need_map";
            return pinMissing();
        }

        private function pinMissing():String
        {
            return pinFits(_makePinText) ? null : _makePinText == "" ? "st_srp_rooms_need_pin" : "st_srp_rooms_pin_4_digits";
        }

        // A room of players alone needs a PIN; a mission's on a server that asks it.
        private function needsPin():Boolean
        {
            return _botSize == NO_BOTS || _botSize == MISSION && win._missionPinNeeded;
        }

        private function chosenMission():Object
        {
            var offered:Object = win.mission(_missionMap);
            return offered != null ? offered : win._missions.length > 0 ? win._missions[0] : null;
        }

        // The offered missions where the maps are listed, a row each, the chosen one marked.
        private function renderMissions():void
        {
            var panel:Rectangle = sidePanel();
            var x:Number = panel.x + 12;
            var w:Number = panel.width - 24;
            caption("st_srp_rooms_part_mission", FORM_TOP, x, w);
            var chosen:Object = chosenMission();
            var pad:int = 6;
            for (var i:int = 0; i < win._missions.length; i++)
            {
                var offered:Object = win._missions[i];
                var y:Number = FORM_TOP + UNDER_HEAD + i * (MISSION_H + 6);
                var on:Boolean = offered == chosen;
                var row:Sprite = framed(x, y, w, MISSION_H, on ? RoomsLook.GOLD : 0x26323C, on ? 0x3C2C10 : 0x080C10);
                var entry:Object = win.entry(offered.map);
                if (entry != null)
                {
                    var picY:int = int((MISSION_H - PIC_H) / 2);
                    var pic:Bitmap = look.mapRender(entry.level, entry.weather, PIC_W, PIC_H, 2);
                    pic.x = pad;
                    pic.y = picY;
                    pic.alpha = on ? 1 : 0.45;
                    row.addChild(pic);
                    var edge:Shape = new Shape();
                    edge.graphics.lineStyle(1, on ? RoomsLook.GOLD : 0x26323C);
                    edge.graphics.drawRect(pad, picY, PIC_W, PIC_H);
                    row.addChild(edge);
                }
                var textX:Number = entry != null ? pad + PIC_W + 12 : 12;
                var textW:Number = w - textX - 12;
                RoomsLook.fitName(look.rowText(row, "", textX, 20, textW, 15, on ? 0xFFFFFF : RoomsLook.LIGHT), offered.title, "");
                var facts:Array = entry != null ? [win.levelName(entry.level)] : [];
                facts.push(LocalizationData.format("st_srp_rooms_mission_time", offered.minutes),
                    offered.least == offered.most ? LocalizationData.format("st_srp_pvb_players", offered.most)
                        : LocalizationData.format("st_srp_rooms_mission_players", offered.least, offered.most));
                RoomsLook.fitName(look.rowText(row, "", textX, 39, textW, 11, RoomsLook.GREY), facts.join("  ·  "), "");
                row.name = "mission:" + offered.map;
                look.presses.add(row, onMission);
                look._content.addChild(row);
            }
        }

        private function onMission(row:Sprite):void
        {
            _missionMap = int(row.name.split(":")[1]);
            RoomsLook.clickSound();
            win.render();
        }

        // Validate the PIN without replacing the focused input.
        private function onPinChange(e:Event):void
        {
            if (_makePin == null)
                return;
            _makePinText = _makePin.text;
            showMissing();
        }

        // The maps: how many pictures the server may draw, all and none, the weathers' heads (each
        // for all maps at once), and a row a map with its small pictures under the heads.
        // The panel at the form's right, where the maps or the missions are listed.
        private function sidePanel():Rectangle
        {
            var x0:Number = FORM_W + 24;
            var panel:Rectangle = new Rectangle(x0, 46, look._w - x0 - MARGIN, look._h - RoomsLook.FOOT_H - 52);
            var frame:Shape = new Shape();
            frame.graphics.lineStyle(1, 0x26323C);
            frame.graphics.beginFill(0x080C10, 0.78);
            frame.graphics.drawRect(panel.x, panel.y, panel.width, panel.height);
            frame.graphics.endFill();
            look._content.addChild(frame);
            return panel;
        }

        private function renderMaps():void
        {
            var panel:Rectangle = sidePanel();
            var x0:Number = panel.x;
            var w:Number = panel.width;
            var tiles:Array = poolTiles();
            var on:int = 0;
            var usable:int = 0;
            for each (var tile:Object in tiles)
                if (tile.usable)
                {
                    usable++;
                    if (tile.on)
                        on++;
                }
            var count:TextField = look.rowText(look._content, win.say("st_srp_rooms_maps").toUpperCase() + ": " + on + " / " + usable,
                x0 + 16, MAPS_TOP, 220, 16, RoomsLook.LIGHT);
            // Of more than a vote's cards some are drawn.
            if (on > VOTE_CARDS)
                look.textBeside(count, win.say("st_srp_rooms_pool_hint"), x0 + 16 + count.textWidth + 24, w - count.textWidth - 250, 14, RoomsLook.GREY);
            allAndNone(x0 + w - 16, MAPS_TOP, "maps", onAllMaps);

            var areaX:Number = x0 + 16;
            var areaW:Number = w - 40;
            var picsX:Number = areaW - 2 - COLUMNS.length * PIC_W - (COLUMNS.length - 1) * PIC_GAP;
            for (var c:int = 0; c < COLUMNS.length; c++)
                weatherHead(COLUMNS[c], areaX + picsX + c * (PIC_W + PIC_GAP), 95, tiles);
            look.line(look._content, areaX, 122, areaW);
            var top:Number = 124;
            var room:int = look._h - RoomsLook.FOOT_H - 8 - top;
            var rowH:int = int(room / int(room / ROW_LEAST));
            var area:Sprite = look.scrollBox(areaX, top, areaW, int(room / rowH) * rowH, rowH);
            var rows:Array = mapRows(tiles);
            for (var r:int = 0; r < rows.length; r++)
                area.addChild(mapRow(rows[r], r * rowH, rowH, areaW, picsX));
            look.scrollDone(rows.length * rowH);
        }

        // A weather's head over its pictures: ticked when every map's that can be chosen is.
        private function weatherHead(weather:int, x:Number, y:Number, tiles:Array):void
        {
            var all:Boolean = weatherAllOn(weather, tiles);
            var head:Sprite = new Sprite();
            head.x = x;
            head.y = y;
            head.graphics.beginFill(0x000000, 0.01);
            head.graphics.drawRect(0, 0, PIC_W, WEATHER_H);
            head.graphics.endFill();
            head.addChild(look.box(all, WEATHER_H / 2));
            look.rowText(head, win.weatherName(weather).toUpperCase(), 26, WEATHER_H / 2, PIC_W - 26, 12, RoomsLook.LIGHT, "left", 10);
            pressed(head, "weather:" + weather, onWeather);
            look._content.addChild(head);
        }

        private function weatherAllOn(weather:int, tiles:Array):Boolean
        {
            var any:Boolean = false;
            for each (var tile:Object in tiles)
                if (tile.usable && columnOf(tile.weather) == weather)
                {
                    if (!tile.on)
                        return false;
                    any = true;
                }
            return any;
        }

        private static function columnOf(weather:int):int
        {
            return weather == BEFORE_RAIN ? RAIN : weather;
        }

        // The tiles by map, in the pool's order: {level, tiles, usable, on}.
        private function mapRows(tiles:Array):Array
        {
            var rows:Array = [];
            var at:Object = {};
            for each (var tile:Object in tiles)
            {
                var row:Object = at[String(tile.level)];
                if (row == null)
                {
                    row = {"level": tile.level, "tiles": [], "usable": false, "on": false};
                    at[String(tile.level)] = row;
                    rows.push(row);
                }
                row.tiles.push(tile);
                if (tile.usable)
                {
                    row.usable = true;
                    if (tile.on)
                        row.on = true;
                }
            }
            return rows;
        }

        private function mapRow(map:Object, y:Number, rowH:int, w:Number, picsX:Number):Sprite
        {
            // Of what is over the row's rule.
            var middle:int = (rowH - 1) / 2;
            var row:Sprite = new Sprite();
            row.y = y;
            row.graphics.beginFill(0x1E2830, 1);
            row.graphics.drawRect(0, rowH - 1, w, 1);
            row.graphics.endFill();
            // The whole line up to "Only" takes the click.
            var onlyX:Number = picsX - PIC_GAP - ONLY_W;
            var name:Sprite = new Sprite();
            name.graphics.beginFill(0x000000, 0.01);
            name.graphics.drawRect(0, 0, onlyX - PIC_GAP, rowH - 1);
            name.graphics.endFill();
            name.addChild(look.box(map.on, middle));
            look.rowText(name, win.levelName(map.level), 30, middle, onlyX - PIC_GAP - 30, 16, RoomsLook.LIGHT, "left", 12);
            if (map.usable)
            {
                pressed(name, "map:" + map.level, onMapRow);
                row.addChild(onlyButton(onlyX, middle, "onlyMap:" + map.level, onOnlyMap));
            }
            else
                name.alpha = 0.35;
            row.addChild(name);
            for each (var tile:Object in map.tiles)
            {
                var chip:Sprite = picture(tile);
                chip.x = picsX + COLUMNS.indexOf(columnOf(tile.weather)) * (PIC_W + PIC_GAP);
                chip.y = middle - PIC_H / 2;
                row.addChild(chip);
            }
            return row;
        }

        // A map's picture in a weather: gold round one that is in, dark for one out, all but gone
        // where none of the chosen modes is played.
        private function picture(tile:Object):Sprite
        {
            var chip:Sprite = new Sprite();
            var lit:Boolean = tile.on && tile.usable;
            var pic:Bitmap = look.mapRender(tile.level, tile.weather, PIC_W, PIC_H, 2);
            pic.alpha = lit ? 1 : tile.usable ? 0.35 : 0.1;
            chip.addChild(pic);
            var edge:Shape = new Shape();
            edge.graphics.lineStyle(1, lit ? RoomsLook.GOLD : 0x26323C, tile.usable ? 1 : 0.4);
            edge.graphics.drawRect(0, 0, PIC_W, PIC_H);
            chip.addChild(edge);
            if (tile.usable)
                pressed(chip, "tile:" + tile.key, onTile);
            return chip;
        }

        private function onMapRow(level:String):void
        {
            var tiles:Array = poolTiles();
            var any:Boolean = false;
            for each (var one:Object in tiles)
                if (String(one.level) == level && one.on && one.usable)
                    any = true;
            for each (var tile:Object in tiles)
                if (String(tile.level) == level && tile.usable)
                    _off[tile.key] = any;
            win.render();
        }

        // One map in all its weathers, every other out.
        private function onOnlyMap(level:String):void
        {
            for each (var tile:Object in poolTiles())
                _off[tile.key] = String(tile.level) != level;
            win.render();
        }

        private function onWeather(weather:String):void
        {
            var tiles:Array = poolTiles();
            var out:Boolean = weatherAllOn(int(weather), tiles);
            for each (var tile:Object in tiles)
                if (columnOf(tile.weather) == int(weather))
                    _off[tile.key] = out;
            win.render();
        }

        private function onAllMaps(e:Event):void
        {
            for each (var tile:Object in poolTiles())
                _off[tile.key] = e.currentTarget.data != true;
            win.render();
        }

        private function onTile(key:String):void
        {
            _off[key] = _off[key] != true;
            win.render();
        }

        // Whether the server's bots play an entry of the pool in `mode`.
        private function modeHasBots(mode:int):Boolean
        {
            for (var i:int = 0; i < win._pool.length; i++)
                if (win._pool[i].bots && int(win._pool[i].mode) == mode)
                    return true;
            return false;
        }

        private function modeUsable(mode:int):Boolean
        {
            return _botSize == NO_BOTS || modeHasBots(mode);
        }

        private function modeOn(mode:int):Boolean
        {
            return modeUsable(mode) && _modesOff[String(mode)] != true;
        }

        // Whether a pool entry may be drawn with its map ticked: its mode is chosen, and the bots
        // play it when the room has them.
        private function entryUsable(p:Object):Boolean
        {
            return _modesOff[String(p.mode)] != true && (_botSize == NO_BOTS || p.bots);
        }

        // The modes of the pool's entries, in Modes.tsv's order.
        private function poolModes():Array
        {
            var modes:Array = [];
            for each (var row:Object in Modes.MODES)
                for (var i:int = 0; i < win._pool.length; i++)
                    if (int(win._pool[i].mode) == row.mode)
                    {
                        modes.push(row.mode);
                        break;
                    }
            return modes;
        }

        // The pool's entries by map and weather: a tile takes all its modes. `usable`: one of its
        // entries may be drawn.
        private function poolTiles():Array
        {
            var tiles:Array = [];
            var at:Object = {};
            for (var i:int = 0; i < win._pool.length; i++)
            {
                var e:Object = win._pool[i];
                var key:String = e.level + "_" + e.weather;
                var tile:Object = at[key];
                if (tile == null)
                {
                    tile = {"key": key, "level": e.level, "weather": e.weather, "on": _off[key] != true, "usable": false};
                    at[key] = tile;
                    tiles.push(tile);
                }
                if (entryUsable(e))
                    tile.usable = true;
            }
            return tiles;
        }

        // The pool is in: the defaults of a window opened before it, which had nothing to choose from.
        internal function poolCame():void
        {
            if (_waitsPool)
                _botSize = win.botSize();
            _waitsPool = false;
            defaultPool();
        }

        // The default pool: the server's, the experimental maps out.
        private function defaultPool():void
        {
            _off = {};
            for (var i:int = 0; i < win._pool.length; i++)
                if (win._pool[i].extra)
                    _off[win._pool[i].level + "_" + win._pool[i].weather] = true;
        }

        private function pinFits(pin:String):Boolean
        {
            return /^[0-9]{4}$/.test(pin) || (!needsPin() && pin == "");
        }

        // Whether the pool as chosen has an entry a create can name.
        private function poolChosen():Boolean
        {
            for (var i:int = 0; i < win._pool.length; i++)
                if (chosen(win._pool[i]))
                    return true;
            return false;
        }

        // Whether a pool entry is in the room made: its tile in, its mode chosen, and a bit a create
        // can name it by.
        private function chosen(p:Object):Boolean
        {
            return _off[p.level + "_" + p.weather] != true && entryUsable(p) && p.index < RoomsWire.POOL_BITS;
        }

        private function onCreate(e:Event):void
        {
            // One at a time: a join's PIN and join are still on their way, or
            // this create (the button greyed until its answer).
            if (win._steps.length > 0 || win._busyAt != 0)
                return;
            var typedPin:String = _makePin != null ? _makePin.text : "";
            if (!pinFits(typedPin))
            {
                win.pinRefused();
                return;
            }
            win._code = RoomCode.NONE;
            if (_botSize == MISSION)
            {
                var offered:Object = chosenMission();
                if (offered == null)
                    return;
                send(e, null, RoomsWire.missionRoomText(typedPin, offered.map));
                return;
            }
            var picked:Array = [];
            for (var i:int = 0; i < win._pool.length; i++)
            {
                var p:Object = win._pool[i];
                if (chosen(p))
                    picked.push(p.index);
            }
            if (missing() != null || picked.length == 0)
            {
                win.render();
                return;
            }
            send(e, kept(typedPin), RoomsWire.createText(typedPin, _botSize != NO_BOTS, _botSize, roomVersion(), picked));
        }

        // One request with all of it, answered with the state; given up after 6 s with no answer
        // (RoomsWindow.onTimer, `_busyAt`). `made`: the form to keep once its room is made.
        private function send(e:Event, made:Object, text:String):void
        {
            win.busy(e);
            _making = made;
            _playAtOnce = e.currentTarget.data == true;
            win._fastUntil = getTimer() + 5000;
            RoomsWire.sendText(text);
        }
    }
}
