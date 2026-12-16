package survarium.rooms
{
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.filters.DropShadowFilter;
    import flash.text.TextField;
    import survarium.constants.RoomCode;
    import survarium.data.LocalizationData;

    // The journal's narrow side holds the room settings. On the right each
    // map has a single picture and an attached row of weather choices.
    public class RoomsCreate extends RoomForm
    {
        private static const CARD_W:int = 278;
        private static const STEP:int = 301;
        private static const PICTURE_Y:int = 37;
        private static const PICTURE_H:int = 156;
        private static const WEATHER_Y:int = PICTURE_Y + PICTURE_H + 4;
        private static const WEATHER_H:int = 36;
        private var ui:RoomDetails;
        private var modePage:int = 0;

        // The Back destination distinguishes a standalone visit from a
        // form opened within Rooms, even after changing the bots checkbox.
        internal function get openedFromBots():Boolean { return _back == leaveBots; }
        internal function openFromBots():void { openForm(true,leaveBots); }
        private function leaveBots(event:Event):void { win.show(false); }

        public function RoomsCreate(win:RoomsWindow)
        {
            super(win);
            ui = new RoomDetails(look);
        }

        // Applying the bot filter does not edit the player's map or mode
        // choices. RoomForm.chosen still checks each submitted pool entry.
        override protected function setBots(value:Boolean):void
        {
            _bots = value;
            modePage = 0;
            look._scrollPx = 0;
        }

        override protected function poolModes():Array
        {
            var modes:Array = super.poolModes();
            if (!_bots) return modes;
            var supported:Array = [];
            for each (var mode:int in modes)
                if (modeHasBots(mode)) supported.push(mode);
            return supported;
        }

        internal function render():void
        {
            var host:Sprite = look._content;
            ui.label(host,win.say("st_srp_rooms_name"),23,76,80,16,RoomsLook.GREY);
            ui.label(host,myName(),107,73,190,20,RoomsLook.LIGHT);
            ui.label(host,win.say("st_srp_rooms_pin"),23,111,80,16,RoomsLook.GREY);
            _makePin = look.input(host,107,108,_makePinText);
            _makePin.addEventListener(Event.CHANGE,onPinChange,false,0,true);
            ui.label(host,win.say(_bots ? "st_srp_rooms_pin_hint_bots" : "st_srp_rooms_pin_hint"),
                23,142,276,15,RoomsLook.GREY);
            modes(botSettings());
            renderPool();
            var back:Object = look.button(host,win.say("st_srp_rooms_back"),17,651,140,_back);
            back.name = "roomBack";
            _createButton = look.button(host,win.say("st_srp_rooms_create"),164,651,140,onCreate,null,32,true);
            _createButton.name = "roomCreate";
            _createButton.enabled = canMake();
            if (win._code == RoomCode.NONE)
                ui.label(host,win.say("st_srp_rooms_private_room"),336,656,878,16,RoomsLook.GREY,"center");
            else
            {
                win.message(656);
                var message:TextField = host.getChildAt(host.numChildren - 1) as TextField;
                if (message)
                {
                    message.x = 336;
                    message.width = 878;
                    RoomsLook.fitSize(message,12);
                }
            }
        }

        private function botSettings():int
        {
            var base:Sprite = ui.group(look._content,9,184);
            var sizes:Array = win._botSizes;
            var count:int = _bots ? sizes.length : 0;
            var columns:int = count == 4 ? 2 : 3;
            var h:int = 57 + 36 * Math.ceil(count / columns);
            var toggle:Sprite = ui.group(base,14,0);
            ui.tick(toggle,_bots,0,10);
            ui.label(toggle,win.say("st_srp_rooms_bots"),27,5,245,19,RoomsLook.LIGHT);
            ui.action(ui.target(toggle,278,37),"withBots",onBotsToggle);
            if (_bots && sizes.indexOf(_botSize) < 0)
                _botSize = sizes.indexOf(win._botSize) >= 0 ? win._botSize : int(sizes[0]);
            for (var i:int = 0; i < count; ++i)
            {
                var size:int = sizes[i];
                var span:int = 282 / Math.min(columns,count - int(i / columns) * columns);
                var row:Sprite = ui.strip(base,13 + (i % columns) * span,42 + int(i / columns) * 36,span - 2,34,size == _botSize);
                ui.label(row,LocalizationData.format("st_srp_pvb_team_size",size,size),2,5,span - 6,17,
                    size == _botSize ? RoomsLook.GOLD : RoomsLook.GREY,"center");
                ui.action(row,String(size),onSizeChoice);
            }
            return 188 + h;
        }

        private function modes(y:int):void
        {
            var host:Sprite = look._content;
            var choices:Array = poolModes();
            var capacity:int = Math.max(1,int((641 - y - 38) / 33));
            var pages:int = Math.max(1,Math.ceil(choices.length / capacity));
            modePage = Math.min(modePage,pages - 1);
            var title:String = win.say("st_srp_rooms_modes");
            if (pages > 1)
            {
                title += "   " + (modePage + 1) + " / " + pages;
                for each (var delta:int in [-1,1])
                {
                    var arrow:Sprite = ui.strip(host,delta < 0 ? 14 : 269,y,40,34,false);
                    ui.label(arrow,delta < 0 ? "«" : "»",0,2,40,21,RoomsLook.LIGHT,"center");
                    ui.action(arrow,String(delta),turnPage);
                }
            }
            ui.label(host,title,55,y + 3,212,20,RoomsLook.LIGHT,"center");
            y += 38;
            var start:int = modePage * capacity;
            for (var i:int = start; i < Math.min(start + capacity,choices.length); ++i)
            {
                var mode:int = choices[i];
                var on:Boolean = !_modesOff[String(mode)];
                var row:Sprite = ui.group(host,23,y);
                ui.tick(row,on,0,8);
                ui.emblem(row,mode,27,5,25);
                ui.label(row,win.modeName(mode),57,5,224,16,on ? RoomsLook.LIGHT : RoomsLook.DIM);
                ui.action(ui.target(row,281,33),String(mode),onModeToggle);
                y += 33;
            }
        }

        private function turnPage(e:MouseEvent):void
        {
            var delta:int = int(e.currentTarget.name);
            var capacity:int = Math.max(1,int((641 - e.currentTarget.y - 38) / 33));
            var pages:int = Math.ceil(poolModes().length / capacity);
            modePage = (modePage + pages + delta) % pages;
            RoomsLook.clickSound();
            win.render();
        }

        private function renderPool():void
        {
            var maps:Array = [];
            var byLevel:Object = {};
            var usable:int = 0;
            var selected:int = 0;
            for each (var tile:Object in poolTiles())
            {
                if (!tileUsable(tile)) continue;
                var variants:Array = byLevel[tile.level];
                if (!variants)
                {
                    variants = [];
                    byLevel[tile.level] = variants;
                    maps.push(variants);
                }
                variants.push(tile);
                ++usable;
                if (tile.on) ++selected;
            }
            var host:Sprite = look._content;
            ui.label(host,win.say("st_srp_rooms_pool") + "   " + selected + " / " + usable,340,76,185,20,RoomsLook.LIGHT);
            ui.label(host,win.say("st_srp_rooms_pool_hint"),526,79,464,16,RoomsLook.GREY,"center");
            var area:Sprite = look.scrollBox(340,119,2 * STEP + CARD_W,514);
            var rowH:int = 0;
            var top:int = 0;
            for (var i:int = 0; i < maps.length; ++i)
            {
                if (i && i % 3 == 0)
                {
                    top += rowH + 26;
                    rowH = 0;
                }
                rowH = Math.max(rowH,mapCard(area,maps[i],(i % 3) * STEP,top));
            }
            look.scrollDone(top + rowH);
            // Give the header buttons priority over scrolled, masked cards
            // in the mouse-down fallback used by the game client.
            look.button(host,win.say("st_srp_rooms_all"),1008,73,101,onAll,true,30);
            look.button(host,win.say("st_srp_rooms_nothing"),1119,73,101,onAll,false,30);
        }

        private function mapCard(area:Sprite, tiles:Array, x:int, y:int):int
        {
            var card:Sprite = ui.group(area,x,y);
            var first:Object = tiles[0];
            var preview:Object = first;
            var active:Boolean = false;
            var extra:Boolean = false;
            for each (var tile:Object in tiles)
            {
                extra ||= tile.extra;
                if (!active && tile.on) preview = tile;
                active ||= tile.on;
            }
            ui.tick(card,active,0,9);
            ui.label(card,win.levelName(first.level),27,5,CARD_W - 27,18,
                active ? RoomsLook.LIGHT : RoomsLook.GREY);
            var picture:Sprite = ui.group(card,0,PICTURE_Y);
            showPicture(picture,preview);
            picture.alpha = active ? 1 : .55;
            if (extra)
            {
                var note:TextField = ui.label(card,win.say("st_srp_rooms_experimental"),8,
                    PICTURE_Y + PICTURE_H - 27,CARD_W - 16,15,RoomsLook.GOLD);
                note.filters = [new DropShadowFilter(1,90,0,1,4,4,3)];
            }
            ui.action(ui.target(card,CARD_W,PICTURE_Y + PICTURE_H),String(first.level),onMapRow,area.mask);
            var cols:int = Math.min(3,tiles.length);
            for (var i:int = 0; i < tiles.length; ++i)
            {
                tile = tiles[i];
                var on:Boolean = tile.on;
                var left:int = Math.round((i % cols) * CARD_W / cols);
                var width:int = Math.round((i % cols + 1) * CARD_W / cols) - left;
                var weather:Sprite = ui.group(card,left,WEATHER_Y + int(i / cols) * WEATHER_H);
                ui.tick(weather,on,0,9);
                ui.label(weather,win.weatherName(tile.weather),24,6,width - 27,16,on ? RoomsLook.LIGHT : RoomsLook.DIM);
                var toggle:Sprite = ui.target(weather,width,WEATHER_H);
                ui.action(toggle,tile.key,onTile,area.mask);
                hover(toggle,picture,tile,preview);
            }
            return WEATHER_Y + WEATHER_H * Math.ceil(tiles.length / cols);
        }

        private function hover(toggle:Sprite, picture:Sprite, tile:Object, current:Object):void
        {
            var opacity:Number = picture.alpha;
            toggle.addEventListener(MouseEvent.ROLL_OVER,function(e:MouseEvent):void
            {
                showPicture(picture,tile);
                picture.alpha = 1;
            });
            toggle.addEventListener(MouseEvent.ROLL_OUT,function(e:MouseEvent):void
            {
                showPicture(picture,current);
                picture.alpha = opacity;
            });
        }

        private function showPicture(picture:Sprite, tile:Object):void
        {
            if (picture.numChildren) picture.removeChildAt(0);
            picture.addChild(look.mapRender(tile.level,tile.weather,CARD_W,PICTURE_H));
        }
    }
}
