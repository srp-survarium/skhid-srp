package survarium.rooms
{
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.player.LocalPlayerProfile;
    import survarium.controls.PlayerInfo;
    import survarium.constants.RoomCode;

    // Making a private room: required PIN, modes, and the pool's map and
    // weather tiles. It opens as
    // the player's last room made by hand, which the server keeps (`S1;F`,
    // the owner's of 2026-10-20) and the window has had since the lobby
    // came up (RoomsWindow._form; the owner's of 2026-10-25: opened filled,
    // nothing applied after it is drawn); the defaults until then.
    public class RoomForm
    {
        protected var win:RoomsWindow;
        protected var look:RoomsSkin;
        // The pool's tiles out (by "level_weather") and the modes out.
        private var _off:Object = {};
        protected var _modesOff:Object = {};
        // What the create on its way makes (`kept`): the window's start
        // once its room is made (`made`, Back pressed meanwhile too); none
        // once it is refused or Play chosen instead (`notMade`).
        private var _making:Object = null;
        internal var _makePin:TextField;
        // What was typed in it, kept across redraws (a tile clicked, a mode).
        internal var _makePinText:String = "";
        // With bots (the owner's of 2026-11-05): only the maps and modes the
        // server's bots play are offered, the others greyed.
        protected var _bots:Boolean = false;
        // The button stores a weak listener. Keep the actual listener here
        // for the form's lifetime, including redraws after a pool update.
        protected var _back:Function;
        // Its team size, one the server offers (RoomsWindow._botSizes; the
        // owner's of 2026-11-29: 10 v 10 too); 0 until the pool came.
        protected var _botSize:int = 0;
        protected var _createButton:Object;

        public function RoomForm(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        internal function onNew(e:Event):void
        {
            openForm(false,backToList);
        }

        // Home opens this same form. Only the form's Create sends a request.
        internal function openForm(withBots:Boolean, back:Function):void
        {
            // The maintenance rule: no room made (the server's; presets.md).
            if (!LocalPlayerProfile.mayCreate())
                return;
            _back = back;
            win._openedByPlayAt = 0;
            win._view = "create";
            win._code = RoomCode.NONE;
            look._scrollPx = 0;
            if (win._poolTotal < 0)
                win.ask(RoomsWire.POOL, RoomsWire.POOL_ASK_ROWS);
            start(win._form);
            setBots(withBots);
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

        private function backToList(e:Event):void
        {
            win._view = "list";
            win._code = RoomCode.NONE;
            look._scrollPx = 0;
            win.render();
        }

        // Validate the PIN without replacing the focused input.
        protected function onPinChange(e:Event):void
        {
            if (_makePin == null)
                return;
            _makePinText = _makePin.text;
            if (_createButton != null)
                _createButton.enabled = canMake();
        }

        protected function myName():String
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

        protected function onSizeChoice(e:Event):void
        {
            chooseSize(int(e.currentTarget.name));
        }

        protected function chooseSize(size:int):void
        {
            RoomsLook.clickSound();
            _botSize = size;
            win.render();
        }

        protected function onBotsToggle(e:Event):void
        {
            flipBots();
        }

        // Turned on, it takes out every map and mode the bots play none of
        // (the owner's of 2026-11-05: "all maps regimes are unclicked"); they
        // stay out when it is turned off again.
        protected function flipBots():void
        {
            RoomsLook.clickSound();
            setBots(!_bots);
            win.render();
        }

        protected function setBots(value:Boolean):void
        {
            _bots = value;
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
        }

        // Whether the server's bots play an entry of the pool in `mode`.
        protected function modeHasBots(mode:int):Boolean
        {
            for (var i:int = 0; i < win._pool.length; i++)
                if (win._pool[i].bots && int(win._pool[i].mode) == mode)
                    return true;
            return false;
        }

        // Whether a tile may be chosen: any, or with bots one they play.
        protected function tileUsable(tile:Object):Boolean
        {
            return !_bots || tile.bots;
        }

        protected function onModeToggle(e:Event):void
        {
            flipMode(e.currentTarget.name);
        }

        protected function flipMode(mode:String):void
        {
            RoomsLook.clickSound();
            _modesOff[mode] = _modesOff[mode] != true;
            win.render();
        }

        protected function onMapRow(e:Event):void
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

        // The modes of the pool's entries, in Modes.tsv's order.
        protected function poolModes():Array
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

        // The pool's entries by map and weather: a tile takes all its modes.
        protected function poolTiles():Array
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
        protected function canMake():Boolean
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

        protected function onAll(e:Event):void
        {
            var on:Boolean = e.currentTarget.data == true;
            var tiles:Array = poolTiles();
            // With bots, the greyed tiles stay as they are.
            for (var i:int = 0; i < tiles.length; i++)
                if (tileUsable(tiles[i]))
                    _off[tiles[i].key] = !on;
            win.render();
        }

        protected function onTile(e:Event):void
        {
            RoomsLook.clickSound();
            var key:String = e.currentTarget.name;
            _off[key] = _off[key] != true;
            win.render();
        }

        protected function onCreate(e:Event):void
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
