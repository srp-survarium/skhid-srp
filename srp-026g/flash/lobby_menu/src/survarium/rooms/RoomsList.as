package survarium.rooms
{
   import survarium.Util;
    import flash.display.Bitmap;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.text.TextField;
    import survarium.constants.RoomFit;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.data.LocalizationData;
    import survarium.player.LocalPlayerProfile;

    // The list, after the design: the table of the rooms on the left, the
    // room chosen on the right with its map's render, its facts and its
    // members (`S1;G`, the owner's of 2026-10-20: "down there is enough
    // space for a list of players"), and JOIN (Queue for a full room).
    public class RoomsList extends RoomDirectory
    {
        private static const SIDE_W:Number = RoomsSkin.LIST_SIDE;
        private static const TOP:Number = RoomsSkin.LIST_TOP;
        private static const MEMBERS_W:Number = SIDE_W - 32;

        private var _membersH:Number = 150;

        public function RoomsList(win:RoomsWindow)
        {
            super(win);
        }

        internal function render():void
        {
            var tableW:Number = look._w - SIDE_W - 42;
            look.listCount(win);
            notice(TOP, 220, 360);
            var heads:Array = ["st_srp_rooms_name", "st_srp_rooms_level", "st_srp_rooms_max", "st_srp_rooms_map",
                "st_srp_rooms_players", "st_srp_rooms_state"];
            look.listHeader(win, heads, tableW);
            var inner:Sprite = look.scrollBox(14, TOP + 56, tableW - 12, look._h - RoomsLook.FOOT_H - TOP - 64);
            var sel:Object = null;
            if (win._rooms.length == 0)
                look.text(inner, win.say(win.playLit() ? "st_srp_rooms_none" : LocalPlayerProfile.mayCreate() ? "st_srp_rooms_none_no_play" : "st_srp_rooms_none_quiet"), 0, 14, tableW - 20, 16, RoomsLook.GREY);
            for (var i:int = 0; i < win._rooms.length; i++)
            {
                var room:Object = win._rooms[i];
                if (_selKey == 0)
                    _selKey = room.key;
                var on:Boolean = room.key == _selKey;
                if (on)
                    sel = room;
                var row:Sprite = new Sprite();
                row.y = i * RoomsSkin.LIST_ROW;
                look.tableRow(row, tableW - 12, on);
                var tw:Number = tableW - 12;
                // Our own room (the All rooms tab) in the yellow of a member's
                // Rooms tab.
                var mine:Boolean = win._room != null && room.key == win._room.key;
                // A long name cut to its column, as the members' names are.
                RoomsLook.fitName(look.text(row, "", 10, RoomsSkin.CELL_Y, columnW(0, tw) - 10, RoomsSkin.CELL_FONT, mine ? RoomsLook.YELLOW : on ? 0xFFFFFF : RoomsLook.LIGHT),
                    RoomKind.marks(room.kind).concat([room.name]).join(" · "), "");
                look.text(row, String(Util.equipmentLevel(room.level)), columnX(1, tw), RoomsSkin.CELL_Y, columnW(1, tw), RoomsSkin.CELL_FONT, RoomsLook.LIGHT);
                // A private room has no max level: its cell empty.
                look.text(row, RoomKind.isPrivate(room.kind) ? "" : win.levelText(room.max), columnX(2, tw), RoomsSkin.CELL_Y, columnW(2, tw), RoomsSkin.CELL_FONT, RoomsLook.LIGHT);
                var e:Object = win.entry(room.map);
                // The next map, its weather under it; no card leads alone yet
                // (a tie, no votes): the start draws one.
                if (e != null)
                {
                    // A long name smaller first, at most to its weather's size, then cut.
                    var mapName:TextField = look.text(row, win.levelName(e.level), columnX(3, tw), RoomsSkin.UPPER_Y, columnW(3, tw), RoomsSkin.UPPER_FONT, RoomsLook.GREY);
                    mapName.y += RoomsLook.fitSize(mapName, 12) / 2;
                    look.text(row, win.weatherName(e.weather), columnX(3, tw), RoomsSkin.LOWER_Y, columnW(3, tw), RoomsSkin.LOWER_FONT, RoomsLook.DIM);
                }
                else
                    look.text(row, room.phase == RoomPhase.VOTE ? win.say("st_srp_rooms_voting") : "", columnX(3, tw), RoomsSkin.CELL_Y, columnW(3, tw), RoomsSkin.STATE_FONT,
                        RoomsLook.GREY);
                // Its players, its free places under them as the map's weather is (the owner's of
                // 2026-12-14: "it is still not obvious how many free places are in the room").
                look.text(row, RoomsLook.fill(room, room.players), columnX(4, tw), RoomsSkin.UPPER_Y, columnW(4, tw), RoomsSkin.UPPER_FONT, RoomsLook.LIGHT);
                look.text(row, LocalizationData.format("st_srp_rooms_open_slots", room.free), columnX(4, tw), RoomsSkin.LOWER_Y, columnW(4, tw), RoomsSkin.LOWER_FONT,
                    room.free > 0 ? RoomsLook.GREEN : RoomsLook.DIM);
                _stateCells[String(room.key)] = look.text(row, win.phaseText(room), columnX(5, tw), RoomsSkin.CELL_Y, columnW(5, tw), RoomsSkin.STATE_FONT,
                    room.phase == RoomPhase.IN_MATCH ? RoomsLook.GOLD : room.phase == RoomPhase.VOTE || room.phase == RoomPhase.COUNTDOWN ? RoomsLook.GREEN : RoomsLook.GREY);
                attachRow(inner, row, room);
            }
            look.scrollDone(win._rooms.length * RoomsSkin.LIST_ROW);
            actions();
            renderSide(sel, tableW + 28);
        }

        // The table's columns (name, level, max level, next map, players,
        // state) as shares of its width: each as wide as its header and its
        // texts are in every language (the longest map name at the size it shrinks to, "Any", "11 (+5) / 16"
        // over "свободно: 13", a vote's time), the name the rest (cut to it).
        private static const COLS:Array = [0, 0.189, 0.277, 0.418, 0.715, 0.827, 1];

        internal static function columnX(c:int, w:Number):Number
        {
            return w * COLS[c];
        }

        // A column's texts' width, a gap before the next.
        internal static function columnW(c:int, w:Number):Number
        {
            return w * (COLS[c + 1] - COLS[c]) - 6;
        }

        // The room chosen: its next map's render, what it is, and JOIN. One
        // layout whether a map is known or not (a vote with no card ahead
        // alone, or a room before its vote, has none): the render's place
        // and the two lines under it are kept, so nothing moves as votes come.
        private function renderSide(room:Object, x:Number):void
        {
            look.panel(x, TOP, SIDE_W, look._h - RoomsLook.FOOT_H - TOP - 8);
            _membersBox = null;
            if (room == null)
                return;
            var e:Object = win.entry(room.map);
            // A private room has no max level (the owner's of 2026-10-26).
            var facts:Array = [[win.say("st_srp_rooms_level"), String(Util.equipmentLevel(room.level))]];
            if (!RoomKind.isPrivate(room.kind))
                facts.push([win.say("st_srp_rooms_max"), win.levelText(room.max)]);
            facts.push([win.say("st_srp_rooms_players"), RoomsLook.fill(room, room.players)],
                [win.say("st_srp_rooms_state"), win.phaseText(room)]);
            // Its members below the facts (the owner's of 2026-10-20, "below
            // state"): the map's render made up to 60 lower when the panel is
            // short for the rows its players need at 18 each (two columns).
            var bottom:Number = look._h - RoomsLook.FOOT_H - 14;
            var above:Number = 12 + 30 + 48 + facts.length * 26 + (RoomKind.hasPin(room.kind) ? 36 : 0) + 10;
            var need:int = memberRows(room) * 18;
            var picH:int = 150 - int(Math.max(0, Math.min(60, need - (bottom - TOP - 150 - above))));
            if (e != null)
            {
                // Made (and kept) at its full height, its middle shown: one
                // render a map and weather, whatever the room's players.
                // (A mask over a Sprite, as scrollBox's.)
                var crop:Shape = new Shape();
                crop.graphics.beginFill(0x000000, 1);
                crop.graphics.drawRect(x, TOP, SIDE_W, picH);
                crop.graphics.endFill();
                look._content.addChild(crop);
                var framed:Sprite = new Sprite();
                var pic:Bitmap = look.mapRender(e.level, e.weather, SIDE_W, 150);
                pic.x = x;
                pic.y = TOP - int((150 - picH) / 2);
                framed.addChild(pic);
                look._content.addChild(framed);
                framed.mask = crop;
            }
            else
            {
                picH = look.waitingMap(x,picH);
            }
            var y:Number = TOP + picH + 12;
            look.text(look._content, room.name, x + 16, y, SIDE_W - 32, 20, 0xFFFFFF);
            y += 30;
            if (e != null)
            {
                // The map and its weather, the mode under them (the three
                // are too long for one line in most languages).
                look.text(look._content, win.levelName(e.level) + " · " + win.weatherName(e.weather), x + 16, y, SIDE_W - 32, 15,
                    RoomsLook.GREY);
                look.text(look._content, win.modeName(e.mode), x + 16, y + 20, SIDE_W - 32, 15, RoomsLook.GREY);
            }
            else
                look.text(look._content, win.say("st_srp_rooms_map_by_vote"), x + 16, y, SIDE_W - 32, 15, RoomsLook.GREY);
            y += 48;
            for (var i:int = 0; i < facts.length; i++)
            {
                look.text(look._content, facts[i][0], x + 16, y, 140, 15, RoomsLook.DIM);
                var cell:TextField = look.text(look._content, facts[i][1], x + 160, y, SIDE_W - 176, 15, RoomsLook.LIGHT);
                if (i == facts.length - 1)
                    _stateCells["side"] = cell;
                y += 26;
            }
            if (RoomKind.hasPin(room.kind))
            {
                y += 6;
                look.text(look._content, win.say("st_srp_rooms_pin"), x + 16, y + 4, 60, 15, RoomsLook.DIM);
                _joinPin = look.input(look._content, x + 160, y, _pinText);
                pinAsked(room);
                y += 30;
            }
            look.line(look._content, x + 16, y + 2, SIDE_W - 32);
            y += 10;
            _membersBox = new Sprite();
            _membersBox.x = x + 16;
            _membersBox.y = y;
            look._content.addChild(_membersBox);
            _membersH = bottom - y;
            drawMembers();
        }

        // The rows the list of a room of the table needs in two columns (the
        // render above is made lower for them): half its players.
        private function memberRows(room:Object):int
        {
            var n:int = Math.min(RoomsWire.MEMBERS_MAX, RoomsLook.occupied(room, room.players));
            return Math.max(1, int((n + 1) / 2));
        }

        // The chosen room's members in two columns (one layout, however many;
        // the owner's of 2026-10-29), in the room's order, never by side (the
        // owner's of 2026-11-13: "always like at voting"; those in its match
        // gold). Each row: the equipment level
        // in a column of its own, the red mark of a kit that cannot play,
        // the name cut to what is left (`fitName`).
        internal function drawMembers():void
        {
            var box:Sprite = _membersBox;
            _listHits = [];
            if (box == null)
                return;
            while (box.numChildren > 0)
                box.removeChildAt(0);
            var room:Object = chosenRoom();
            if (win._view != "list" || room == null || win._seen == null || win._seen.key != room.key)
                return;
            var all:Array = win._seen.members;
            var occupied:int = RoomsLook.occupied(room, all.length);
            var rows:int = Math.max(1, Math.ceil(occupied / 2));
            var rowH:int = int(Math.max(12, Math.min(22, _membersH / rows)));
            var size:int = rowH >= 20 ? 14 : rowH >= 17 ? 13 : 12;
            var colW:Number = (MEMBERS_W - 12) / 2;
            for (var i:int = 0; i < occupied; i++)
            {
                var x:Number = int(i / rows) * (colW + 12);
                var y:Number = (i % rows) * rowH;
                if (y + rowH > _membersH + 2)
                    continue;
                if (i < all.length)
                    drawMember(box, all[i], x, y, colW, rowH, size);
                else
                    look.botSlot(box, x + 30, y + int((rowH - size - 4) / 2), colW - 30, size, room.phase == RoomPhase.IN_MATCH);
            }
        }

        private function drawMember(box:Sprite, m:Object, x:Number, y:Number, w:Number, rowH:int, size:int):void
        {
            var row:Sprite = new Sprite();
            row.x = x;
            row.y = y;
            // The whole row takes the mouse (alpha 0 is not hit).
            row.graphics.beginFill(0x000000, 0.01);
            row.graphics.drawRect(0, 0, w, rowH);
            row.graphics.endFill();
            box.addChild(row);
            var top:Number = int((rowH - size - 4) / 2);
            // The level in its own column, right-aligned: never under the name.
            look.text(row, String(Util.equipmentLevel(m.gear)), 4, top + 1, 22, size - 1, m.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.DIM, "right");
            var nameX:Number = 30;
            if (m.fit != RoomFit.YES)
            {
                var mark:Shape = new Shape();
                mark.graphics.beginFill(RoomsLook.RED, 1);
                mark.graphics.drawCircle(37, rowH / 2, Math.min(6, rowH / 2 - 1));
                mark.graphics.endFill();
                row.addChild(mark);
                look.text(row, "!", 31, top, 12, size - 2, 0xFFFFFF, "center");
                nameX = 46;
            }
            // A squad's icon after the name: the name gives it its room.
            var iconW:Number = m.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var nameField:TextField = look.text(row, "", nameX, top, w - nameX - iconW, size, RoomsLook.memberColour(m));
            RoomsLook.fitName(nameField, m.name, "");
            look.squadIcon(row, nameField, m.squad, m.squad == RoomsLook.ourSquad(win._seen.members), Math.min(14, rowH - 4));
            _listHits.push({"control": row, "name": m.name, "how": LobbyMenu.PLAYER_INFO_BY_ACCOUNT,
                "player": m.account});
        }

    }
}
