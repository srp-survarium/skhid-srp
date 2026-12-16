package survarium.rooms
{
    import flash.display.Bitmap;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import survarium.data.LocalizationData;

    // The original 0.26 room layout. Both movies use the same form model.
    public class RoomsCreate extends RoomForm
    {
        private static const FORM_W:Number = RoomsSkin.FORM_WIDTH;
        private static const TRACK_X:Number = 14;

        public function RoomsCreate(win:RoomsWindow)
        {
            super(win);
        }

        internal function render():void
        {
            var y:Number = RoomsSkin.FORM_TOP;
            look.text(look._content, win.say("st_srp_rooms_name").toUpperCase(), 14, y, 100, 12, RoomsLook.DIM);
            look.text(look._content, myName(), 110, y - 3, FORM_W - 110, 17, RoomsLook.LIGHT);
            y += 30;
            look.text(look._content, win.say("st_srp_rooms_pin").toUpperCase(), 14, y + 4, 100, 12, RoomsLook.DIM);
            _makePin = look.input(look._content, 110, y, _makePinText);
            _makePin.addEventListener(Event.CHANGE, onPinChange, false, 0, true);
            // With bots the PIN may stay empty: anyone joins from the list (the owner's of
            // 2026-12-07: "allow with bots rooms without pins").
            var hintX:Number = FORM_W < 360 ? 110 : 190;
            if (hintX == 110)
                y += 24;
            RoomsLook.fitName(look.text(look._content, "", hintX, y + 4, FORM_W - hintX, 14, RoomsLook.GREY),
                win.say(_bots ? "st_srp_rooms_pin_hint_bots" : "st_srp_rooms_pin_hint"), "");
            y += 38;
            // Only private rooms can be made by hand; public rooms grow
            // with Play's demand. A private room is started by its owner.
            var info:TextField = look.text(look._content, win.say("st_srp_rooms_private_room"),
                TRACK_X, y + 4, FORM_W - TRACK_X, 14, RoomsLook.GOLD);
            info.multiline = info.wordWrap = true;
            info.height = Math.ceil(info.textHeight) + 6;
            y += Math.max(34, info.height + 12);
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
                    if (si > 0 && si % RoomsSkin.SIZE_COLUMNS == 0)
                        y += 26;
                    var sizeBox:Sprite = sizeChoice(40 + (si % RoomsSkin.SIZE_COLUMNS) * 110, y, int(win._botSizes[si]));
                    sizeBox.addEventListener(MouseEvent.CLICK, onSizeChoice, false, 0, true);
                    look.route(sizeBox, function(control:DisplayObject, e:MouseEvent):void
                    {
                        chooseSize(int(control.name));
                    });
                    look._content.addChild(sizeBox);
                }
            }
            y += 38;
            // The modes the server's pool offers, in Modes.tsv's order: the three kinds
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
            var made:Array = look.footer([[win.say("st_srp_rooms_back"), _back, null], [win.say("st_srp_rooms_create"), onCreate, null]]);
            // No map chosen: nothing to make, the button is off.
            made[0].name = "roomBack";
            _createButton = made[1];
            _createButton.enabled = canMake();
            renderPool();
        }

        // The pool: a row a map, its checkbox and name, then a tile a weather
        // with that weather's render; a tile takes all the modes of its map
        // and weather.
        private function renderPool():void
        {
            var x0:Number = FORM_W + 24;
            var w:Number = look._w - x0 - 14;
            var top:Number = RoomsSkin.FORM_TOP - 4;
            look.panel(x0, top, w, look._h - RoomsLook.FOOT_H - top - 6);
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
                x0 + 16, top + 12, 260, 16, RoomsLook.LIGHT);
            look.text(look._content, win.say("st_srp_rooms_pool_hint"), x0 + 230, top + 14, w - 430, 14, RoomsLook.GREY);
            look.button(look._content, win.say("st_srp_rooms_all"), x0 + w - 190, top + 8, 84, onAll, true);
            look.button(look._content, win.say("st_srp_rooms_nothing"), x0 + w - 100, top + 8, 84, onAll, false);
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
            top += 48;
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
            RoomsLook.fitSize(look.text(toggle, label, 26, 12, FORM_W - 40, 16, RoomsLook.LIGHT), 12);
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
    }
}
