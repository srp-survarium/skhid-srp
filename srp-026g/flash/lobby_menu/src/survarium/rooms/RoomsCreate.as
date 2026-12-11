package survarium.rooms
{
    import flash.display.Bitmap;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.player.LocalPlayerProfile;
    import survarium.controls.PlayerInfo;
    import survarium.constants.GameMode;
    import survarium.constants.RoomCode;
    import survarium.data.LocalizationData;

    // Making a private room: required PIN, modes, and the pool's map and
    // weather tiles. It opens as
    // the player's last room made by hand, which the server keeps (`S1;F`,
    // the owner's of 2026-10-20) and the window has had since the lobby
    // came up (RoomsWindow._form; the owner's of 2026-10-25: opened filled,
    // nothing applied after it is drawn); the defaults until then.
    public class RoomsCreate
    {
        private static const FORM_W:Number = 420;
        // The protective device's three kinds together (the owner, 2026-10-26), then team deathmatch,
        // Research, free for all and Artifact Hunt.
        private static const MODE_ORDER:Array = [GameMode.GATHER_VICTORY_ITEMS, GameMode.VICTORY_ITEMS_SPAWN, GameMode.BLACKOUT,
            GameMode.TEAM_DEATHMATCH, GameMode.RESEARCH, GameMode.FREEZE_TAG, GameMode.FREE_FOR_ALL, GameMode.ARTEFACT_HUNT,
            GameMode.CATCH_THE_BATTERY, GameMode.ARMS_RACE];
        private static const TRACK_X:Number = 14;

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
        // With bots (the owner's of 2026-11-05): only the maps and modes the
        // server's bots play are offered, the others greyed.
        private var _bots:Boolean = false;
        // Its team size, one the server offers (RoomsWindow._botSizes; the
        // owner's of 2026-11-29: 10 v 10 too); 0 until the pool came.
        private var _botSize:int = 0;
        private var _createButton:Object;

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
            win._openedByPlayAt = 0;
            win._view = "create";
            win._code = RoomCode.NONE;
            look._scrollPx = 0;
            if (win._poolTotal < 0)
                win.ask(RoomsWire.POOL, RoomsWire.POOL_ASK_ROWS);
            start(win._form);
            win.render();
        }

        // The window's start: the settings of the player's last room made
        // by hand (`form`, RoomsWindow._form), or the defaults while the
        // window has none: every mode, the pool without the experimental maps,
        // no PIN. Its PIN pretyped (the owner's of 2026-11-19).
        private function start(form:Object):void
        {
            if (form == null)
            {
                _modesOff = {};
                _makePinText = "";
                defaultPool();
                return;
            }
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
        // `index / BITS_PER_CHUNK`); its PIN, "" unless of 4 digits (a server
        // of before sends none).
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
            return {"modesOff": modesOff, "off": off, "pin": pin};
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
            return {"modesOff": modesOff, "off": off, "pin": pin};
        }

        // RoomsWindow: a room new to us, ours, came while a create was on
        // its way. The server keeps the settings it was made with (room_remember):
        // the window's next start, kept with them.
        internal function made():void
        {
            if (_making != null)
                win._form = _making;
            _making = null;
        }

        // RoomsWindow: the create was refused (a code), or Play chosen
        // instead: nothing was kept.
        internal function notMade():void
        {
            _making = null;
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
            var y:Number = 50;
            look.text(look._content, win.say("st_srp_rooms_name").toUpperCase(), 14, y, 100, 12, RoomsLook.DIM);
            look.text(look._content, myName(), 110, y - 3, FORM_W - 110, 17, RoomsLook.LIGHT);
            y += 30;
            look.text(look._content, win.say("st_srp_rooms_pin").toUpperCase(), 14, y + 4, 100, 12, RoomsLook.DIM);
            _makePin = look.input(look._content, 110, y, _makePinText);
            _makePin.addEventListener(Event.CHANGE, onPinChange, false, 0, true);
            // With bots the PIN may stay empty: anyone joins from the list (the owner's of
            // 2026-12-07: "allow with bots rooms without pins").
            RoomsLook.fitName(look.text(look._content, "", 190, y + 4, FORM_W - 190, 14, RoomsLook.GREY),
                win.say(_bots ? "st_srp_rooms_pin_hint_bots" : "st_srp_rooms_pin_hint"), "");
            y += 38;
            // Only private rooms can be made by hand; public rooms grow
            // with Play's demand. A private room is started by its owner.
            look.text(look._content, win.say("st_srp_rooms_private_room"), TRACK_X, y + 4, FORM_W - TRACK_X, 14, RoomsLook.GOLD);
            // With bots, always there (the owner's of 2026-11-05).
            y += 34;
            var botsToggle:Sprite = toggleRow(y, _bots, win.say("st_srp_rooms_bots"));
            botsToggle.addEventListener(MouseEvent.CLICK, onBotsToggle, false, 0, true);
            look.route(botsToggle, function(control:DisplayObject, e:MouseEvent):void
            {
                flipBots();
            });
            look._content.addChild(botsToggle);
            // With bots, its team size under it: a box a size, on one line
            // (the owner's of 2026-11-29: "they cannot choose to play 10vs10").
            if (_bots)
            {
                if (win._botSizes.indexOf(_botSize) < 0)
                    _botSize = win._botSizes.indexOf(win._botSize) >= 0 ? win._botSize : int(win._botSizes[0]);
                y += 26;
                for (var si:int = 0; si < win._botSizes.length; si++)
                {
                    var sizeBox:Sprite = sizeChoice(40 + si * 110, y, int(win._botSizes[si]));
                    sizeBox.addEventListener(MouseEvent.CLICK, onSizeChoice, false, 0, true);
                    look.route(sizeBox, function(control:DisplayObject, e:MouseEvent):void
                    {
                        chooseSize(int(control.name));
                    });
                    look._content.addChild(sizeBox);
                }
            }
            y += 38;
            // The modes the server's pool offers, in MODE_ORDER: the three kinds
            // of protective device apart (plain, chargers, blackout), team
            // deathmatch, Research and free for all; a mode out takes all its
            // entries out of the pool. Rows of 24 px: four fit where three of 30 did.
            look.text(look._content, win.say("st_srp_rooms_modes").toUpperCase(), 14, y, 260, 12, RoomsLook.DIM);
            y += 22;
            var offered:Array = poolModes();
            for (var mi:int = 0; mi < offered.length; mi++)
            {
                var mode:int = offered[mi];
                // With bots, a mode they do not play is greyed.
                var usable:Boolean = !_bots || modeHasBots(mode);
                var toggle:Sprite = toggleRow(y, usable && _modesOff[String(mode)] != true, win.modeName(mode));
                toggle.name = String(mode);
                if (usable)
                {
                    toggle.addEventListener(MouseEvent.CLICK, onModeToggle, false, 0, true);
                    look.route(toggle, function(control:DisplayObject, e:MouseEvent):void
                    {
                        flipMode(control.name);
                    });
                }
                else
                {
                    toggle.alpha = 0.35;
                    toggle.buttonMode = false;
                }
                look._content.addChild(toggle);
                y += 24;
            }
            win.message(look._h - RoomsLook.FOOT_H - 30);
            var made:Array = look.footer([[win.say("st_srp_rooms_back"), onBack, null], [win.say("st_srp_rooms_create"), onCreate, null]]);
            // No map chosen: nothing to make, the button is off.
            _createButton = made[1];
            _createButton.enabled = canMake();
            renderPool();
        }

        // Validate the PIN without replacing the focused input.
        private function onPinChange(e:Event):void
        {
            if (_makePin == null)
                return;
            _makePinText = _makePin.text;
            if (_createButton != null)
                _createButton.enabled = canMake();
        }

        private function myName():String
        {
            try
            {
                return String(PlayerInfo.nickname);
            }
            catch (e:Error)
            {
            }
            return "";
        }

        // The pool: a row a map, its checkbox and name, then a tile a weather
        // with that weather's render; a tile takes all the modes of its map
        // and weather.
        private function renderPool():void
        {
            var x0:Number = FORM_W + 24;
            var w:Number = look._w - x0 - 14;
            var frame:Shape = new Shape();
            frame.graphics.lineStyle(1, 0x26323C);
            frame.graphics.beginFill(0x080C10, 0.78);
            frame.graphics.drawRect(x0, 46, w, look._h - RoomsLook.FOOT_H - 52);
            frame.graphics.endFill();
            look._content.addChild(frame);
            var tiles:Array = poolTiles();
            var on:int = 0;
            var usable:int = 0;
            for (var t:int = 0; t < tiles.length; t++)
                if (tileUsable(tiles[t]))
                {
                    usable++;
                    if (tiles[t].on)
                        on++;
                }
            look.text(look._content, win.say("st_srp_rooms_pool").toUpperCase() + ": " + on + " / " + usable,
                x0 + 16, 58, 260, 16, RoomsLook.LIGHT);
            look.text(look._content, win.say("st_srp_rooms_pool_hint"), x0 + 230, 60, w - 430, 14, RoomsLook.GREY);
            look.button(look._content, win.say("st_srp_rooms_all"), x0 + w - 190, 54, 84, onAll, true);
            look.button(look._content, win.say("st_srp_rooms_nothing"), x0 + w - 100, 54, 84, onAll, false);
            // The maps in the pool's order, each with its weathers.
            var rows:Array = [];
            var at:Object = {};
            for (var i:int = 0; i < tiles.length; i++)
            {
                var tile:Object = tiles[i];
                var row:Object = at[String(tile.level)];
                if (row == null)
                {
                    row = {"level": tile.level, "tiles": []};
                    at[String(tile.level)] = row;
                    rows.push(row);
                }
                row.tiles.push(tile);
            }
            // The map's name on its own line, its weathers' tiles under it,
            // as wide as the pool lets three be.
            var top:Number = 94;
            var areaW:Number = w - 40;
            var cw:int = int((areaW - 4 - 2 * 10) / 3);
            var ch:int = int(cw * 9 / 16);
            var rowH:int = 28 + ch + 14;
            var area:Sprite = look.scrollBox(x0 + 16, top, areaW, look._h - RoomsLook.FOOT_H - 6 - top - 8);
            var y:Number = 0;
            for (var r:int = 0; r < rows.length; r++)
            {
                var map:Object = rows[r];
                var any:Boolean = false;
                var rowUsable:Boolean = false;
                for (var c:int = 0; c < map.tiles.length; c++)
                    if (tileUsable(map.tiles[c]))
                    {
                        rowUsable = true;
                        if (map.tiles[c].on)
                            any = true;
                    }
                var check:Sprite = new Sprite();
                check.x = 0;
                check.y = y - 12;
                // The whole line takes the click, the gap between the box and
                // the name too.
                var line_hit:Shape = new Shape();
                line_hit.graphics.beginFill(0x000000, 0.01);
                line_hit.graphics.drawRect(0, 10, areaW - 4, 26);
                line_hit.graphics.endFill();
                check.addChild(line_hit);
                check.addChild(look.box(any));
                look.text(check, win.levelName(map.level), 24, 13, areaW - 40, 16, RoomsLook.LIGHT);
                check.mouseChildren = false;
                check.name = String(map.level);
                // With bots, a map whose tiles they play none of is greyed.
                if (rowUsable)
                {
                    check.buttonMode = true;
                    check.addEventListener(MouseEvent.CLICK, onMapRow, false, 0, true);
                }
                else
                    check.alpha = 0.35;
                area.addChild(check);
                for (var k:int = 0; k < map.tiles.length; k++)
                {
                    var one:Object = map.tiles[k];
                    var oneUsable:Boolean = tileUsable(one);
                    var lit:Boolean = one.on && oneUsable;
                    var chip:Sprite = new Sprite();
                    chip.x = 2 + k * (cw + 10);
                    chip.y = y + 28;
                    var pic:Bitmap = look.mapRender(one.level, one.weather, cw, ch);
                    pic.alpha = lit ? 1 : 0.35;
                    chip.addChild(pic);
                    var edge:Shape = new Shape();
                    edge.graphics.beginFill(0x000000, 0.66);
                    edge.graphics.drawRect(0, ch - 22, cw, 22);
                    edge.graphics.endFill();
                    edge.graphics.lineStyle(2, lit ? RoomsLook.GOLD : 0x26323C);
                    edge.graphics.drawRect(0, 0, cw, ch);
                    chip.addChild(edge);
                    look.text(chip, win.weatherName(one.weather).toUpperCase() + (one.extra ? " · " + win.say("st_srp_rooms_experimental").toUpperCase() : ""),
                        0, ch - 22 + 3, cw, 12, oneUsable ? 0xFFFFFF : 0x6A747C, "center");
                    chip.mouseChildren = false;
                    chip.name = one.key;
                    if (oneUsable)
                    {
                        chip.buttonMode = true;
                        chip.addEventListener(MouseEvent.CLICK, onTile, false, 0, true);
                    }
                    area.addChild(chip);
                }
                look.line(area, 0, y + rowH - 6, areaW - 4);
                y += rowH;
            }
            look.scrollDone(y);
        }

        // A checkbox line of the form at `y`: its box and its text, the whole
        // line taking the click.
        private function toggleRow(y:Number, on:Boolean, label:String):Sprite
        {
            var toggle:Sprite = new Sprite();
            toggle.x = 14;
            toggle.y = y - 14;
            var area:Shape = new Shape();
            area.graphics.beginFill(0x000000, 0.01);
            area.graphics.drawRect(0, 10, FORM_W - 28, 22);
            area.graphics.endFill();
            toggle.addChild(area);
            toggle.addChild(look.box(on));
            look.text(toggle, label, 26, 12, FORM_W - 40, 16, RoomsLook.LIGHT);
            toggle.buttonMode = true;
            toggle.mouseChildren = false;
            return toggle;
        }

        // A team size's box at x, y and its "N vs N", the whole of it taking
        // the click; checked when it is the one chosen.
        private function sizeChoice(x:Number, y:Number, size:int):Sprite
        {
            var choice:Sprite = new Sprite();
            choice.name = String(size);
            choice.x = x;
            choice.y = y - 14;
            var area:Shape = new Shape();
            area.graphics.beginFill(0x000000, 0.01);
            area.graphics.drawRect(0, 10, 100, 22);
            area.graphics.endFill();
            choice.addChild(area);
            choice.addChild(look.box(size == _botSize));
            look.text(choice, LocalizationData.format("st_srp_pvb_team_size", size, size), 26, 12, 74, 16, RoomsLook.LIGHT);
            choice.buttonMode = true;
            choice.mouseChildren = false;
            return choice;
        }

        private function onSizeChoice(e:Event):void
        {
            chooseSize(int(e.currentTarget.name));
        }

        private function chooseSize(size:int):void
        {
            RoomsLook.clickSound();
            _botSize = size;
            win.render();
        }

        private function onBotsToggle(e:Event):void
        {
            flipBots();
        }

        // Turned on, it takes out every map and mode the bots play none of
        // (the owner's of 2026-11-05: "all maps regimes are unclicked"); they
        // stay out when it is turned off again.
        private function flipBots():void
        {
            RoomsLook.clickSound();
            _bots = !_bots;
            if (_bots)
            {
                var tiles:Array = poolTiles();
                for (var t:int = 0; t < tiles.length; t++)
                    if (!tiles[t].bots)
                        _off[tiles[t].key] = true;
                var modes:Array = poolModes();
                for (var m:int = 0; m < modes.length; m++)
                    if (!modeHasBots(modes[m]))
                        _modesOff[String(modes[m])] = true;
            }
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

        // Whether a tile may be chosen: any, or with bots one they play.
        private function tileUsable(tile:Object):Boolean
        {
            return !_bots || tile.bots;
        }

        private function onModeToggle(e:Event):void
        {
            flipMode(e.currentTarget.name);
        }

        private function flipMode(mode:String):void
        {
            RoomsLook.clickSound();
            _modesOff[mode] = _modesOff[mode] != true;
            win.render();
        }

        private function onMapRow(e:Event):void
        {
            RoomsLook.clickSound();
            var level:String = e.currentTarget.name;
            var tiles:Array = poolTiles();
            var any:Boolean = false;
            var i:int;
            for (i = 0; i < tiles.length; i++)
                if (String(tiles[i].level) == level && tiles[i].on && tileUsable(tiles[i]))
                    any = true;
            for (i = 0; i < tiles.length; i++)
                if (String(tiles[i].level) == level && tileUsable(tiles[i]))
                    _off[tiles[i].key] = any;
            win.render();
        }

        // The modes of the pool's entries, in MODE_ORDER.
        private function poolModes():Array
        {
            var modes:Array = [];
            for (var m:int = 0; m < MODE_ORDER.length; m++)
                for (var i:int = 0; i < win._pool.length; i++)
                    if (int(win._pool[i].mode) == MODE_ORDER[m])
                    {
                        modes.push(MODE_ORDER[m]);
                        break;
                    }
            return modes;
        }

        // The pool's entries by map and weather: a tile takes all its modes.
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
                    tile = {"key": key, "level": e.level, "weather": e.weather, "extra": e.extra,
                        "entries": [], "on": _off[key] != true, "bots": false};
                    at[key] = tile;
                    tiles.push(tile);
                }
                tile.entries.push(e);
                if (e.bots)
                    tile.bots = true;
            }
            return tiles;
        }

        // The default pool: the server's, the experimental maps out.
        internal function defaultPool():void
        {
            _off = {};
            for (var i:int = 0; i < win._pool.length; i++)
                if (win._pool[i].extra)
                    _off[win._pool[i].level + "_" + win._pool[i].weather] = true;
        }

        // A map chosen, the PIN typed (with bots, typed or empty), and with bots a team size.
        private function canMake():Boolean
        {
            return poolChosen() && pinFits(_makePinText) && (!_bots || _botSize > 0);
        }

        private function pinFits(pin:String):Boolean
        {
            return /^[0-9]{4}$/.test(pin) || (_bots && pin == "");
        }

        // Whether the pool as chosen has an entry a create can name.
        private function poolChosen():Boolean
        {
            for (var i:int = 0; i < win._pool.length; i++)
                if (chosen(win._pool[i]))
                    return true;
            return false;
        }

        // Whether a pool entry is in the room made: its tile and its mode
        // in, the bots play it when the room has them, and a bit a create
        // can name it by.
        private function chosen(p:Object):Boolean
        {
            return _off[p.level + "_" + p.weather] != true && _modesOff[String(p.mode)] != true && (!_bots || p.bots)
                && p.index < RoomsWire.POOL_BITS;
        }

        private function onAll(e:Event):void
        {
            var on:Boolean = e.currentTarget.data == true;
            var tiles:Array = poolTiles();
            // With bots, the greyed tiles stay as they are.
            for (var i:int = 0; i < tiles.length; i++)
                if (tileUsable(tiles[i]))
                    _off[tiles[i].key] = !on;
            win.render();
        }

        private function onTile(e:Event):void
        {
            RoomsLook.clickSound();
            var key:String = e.currentTarget.name;
            _off[key] = _off[key] != true;
            win.render();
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
            var picked:Array = [];
            for (var i:int = 0; i < win._pool.length; i++)
            {
                var p:Object = win._pool[i];
                if (chosen(p))
                    picked.push(p.index);
            }
            if (!canMake() || picked.length == 0)
            {
                win.render();
                return;
            }
            win.busy(e);
            // The server keeps no settings of a room with bots (its pool is
            // the bots' maps only): the window's start stays as it was.
            _making = _bots ? null : kept(typedPin);
            win._fastUntil = getTimer() + 5000;
            // One request with all of it, answered with the state; given up
            // after 6 s with no answer (RoomsWindow.onTimer, `_busyAt`).
            RoomsWire.sendCreate(RoomsWire.createText(typedPin, _bots, _botSize, picked));
        }
    }
}
