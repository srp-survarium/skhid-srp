package survarium.rooms
{
   import survarium.Util;
    import flash.display.Bitmap;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import scaleform.clik.controls.TextInput;
    import scaleform.gfx.FocusManager;
    import flash.ui.Keyboard;
    import survarium.constants.RoomCode;
    import survarium.constants.RoomFit;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.data.LocalizationData;
    import survarium.player.LocalPlayerProfile;

    // The list, after the design: the table of the rooms on the left in three
    // parts by who may come in (open rooms, rooms with bots, rooms with a
    // PIN; a part with none is not shown), the room chosen on the right with its map's render, its facts and its
    // members (`S1;G`, the owner's of 2026-10-20: "down there is enough
    // space for a list of players"), and JOIN (Queue for a full room).
    public class RoomsList
    {
        private static const SIDE_W:Number = 330;
        private static const MEMBERS_W:Number = SIDE_W - 32;
        private static const ROW_H:int = 42;
        private static const PART_H:int = 28;
        // Where what stands beside the rooms' count begins.
        private static const BESIDE_COUNT:Number = 220;
        // The middles of the row over the table, of the columns' heads and, in a room's row, of its
        // two lines from its own: the two together stand in the row's middle.
        private static const TOP_ROW:Number = 64;
        private static const HEADS_ROW:Number = 94;
        private static const FIRST_LINE:Number = -8;
        private static const SECOND_LINE:Number = 9;
        // A line of the facts beside the table.
        private static const FACT_H:int = 26;
        // The table's parts, in their order: each a text and the rooms in it.
        private static const PARTS:Array = [
            {"name": "st_srp_rooms_part_open", "holds": function(kind:int):Boolean { return !RoomKind.isPrivate(kind); }},
            {"name": "st_srp_rooms_part_bots", "holds": function(kind:int):Boolean { return RoomKind.hasBots(kind) && !RoomKind.hasPin(kind); }},
            {"name": "st_srp_rooms_part_pin", "holds": function(kind:int):Boolean { return RoomKind.hasPin(kind) && !RoomKind.hasMission(kind); }},
            {"name": "st_srp_rooms_part_mission", "holds": RoomKind.hasMission}
        ];

        private var win:RoomsWindow;
        private var look:RoomsLook;
        internal var _selKey:int = 0;
        // The last row pressed, and when: a second press on it soon joins.
        private var _rowKey:int = 0;
        private var _rowAt:int = 0;
        // Its rows' state cells by room key (and the side panel's), so the
        // times change in place.
        internal var _stateCells:Object = {};
        // The rooms as the table shows them, part by part, and each one's
        // row's place in the scrolled box by room key.
        private var _shownRooms:Array = [];
        private var _rowTops:Object = {};
        // A right-click on a member of the side panel: the game's
        // right-click menu with "Show player's information", and its window
        // with the member's kits (LobbyMenu.showPlayerInfoMenu, the
        // player-gear feature); the request names the member by its account
        // (`S1;G`).
        internal var _listHits:Array = [];
        internal var _membersBox:Sprite = null;
        // The height the list has below the facts.
        private var _membersH:Number = 150;
        // The PIN field of a room with one, and what was typed in it, kept
        // across redraws.
        internal var _joinPin:TextField;
        internal var _pinText:String = "";
        // The friend's room whose PIN is asked (0: none), and when: its field
        // takes the keys once drawn in the next seconds (the list asked for
        // comes then).
        private var _pinFor:int = 0;
        private var _pinForAt:int = 0;

        public function RoomsList(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        internal function render():void
        {
            var tableW:Number = look._w - SIDE_W - 42;
            var count:TextField = look.rowText(look._content, win.say("st_srp_rooms_servers") + ": " + win._total, 14, TOP_ROW, 200, 16, RoomsLook.LIGHT);
            // Beside it, up to the table's end: why the last request was refused.
            if (win.refusal() != "")
                RoomsLook.fitLines(look.text(look._content, "", BESIDE_COUNT, 0, 14 + tableW - 12 - BESIDE_COUNT, 15, RoomsLook.REFUSED),
                    win.refusal(), 13, TOP_ROW);
            else if (win._queueKey != 0)
            {
                // Waiting in a full room's queue: our place and its name.
                var queued:String = "";
                for (var qi:int = 0; qi < win._rooms.length; qi++)
                    if (win._rooms[qi].key == win._queueKey)
                        queued = " · " + win._rooms[qi].name;
                look.textBeside(count, win.say("st_srp_rooms_in_queue") + ": " + win._queuePlace + queued, BESIDE_COUNT, 360, 16, RoomsLook.GOLD);
            }
            var heads:Array = ["st_srp_rooms_name", "st_srp_rooms_map_mode", "st_srp_rooms_size", "st_srp_rooms_players",
                "st_srp_rooms_level", "st_srp_rooms_state"];
            // The headers at their rows' x, each as wide as its column: the
            // rows are in the scrolled box (at 14, tableW - 12 wide), the
            // name 10 in.
            var name:TextField = look.rowText(look._content, win.say(heads[0]).toUpperCase(), 24, HEADS_ROW,
                columnW(0, tableW - 12) - 10, 12, RoomsLook.DIM, "left", 10);
            for (var h:int = 1; h < heads.length; h++)
                look.textBeside(name, win.say(heads[h]).toUpperCase(), 14 + columnX(h, tableW - 12), columnW(h, tableW - 12), 12, RoomsLook.DIM, "left", 10);
            look.line(look._content, 14, 106, tableW - 12);
            var inner:Sprite = look.scrollBox(14, 108, tableW - 12, look._h - RoomsLook.FOOT_H - 108 - 8);
            var sel:Object = null;
            if (win._rooms.length == 0)
                look.text(inner, win.say(win.playLit() ? "st_srp_rooms_none" : LocalPlayerProfile.mayCreate() ? "st_srp_rooms_none_no_play" : "st_srp_rooms_none_quiet"), 0, 14, tableW - 20, 16, RoomsLook.GREY);
            var y:int = 0;
            _shownRooms = [];
            _rowTops = {};
            for each (var part:Object in PARTS)
            {
                var headed:Boolean = false;
                for each (var room:Object in win._rooms)
                {
                    if (!part.holds(room.kind))
                        continue;
                    if (!headed)
                    {
                        var band:Shape = new Shape();
                        band.graphics.beginFill(0x1C2329, 1);
                        band.graphics.drawRect(0, y, tableW - 12, PART_H - 1);
                        band.graphics.endFill();
                        inner.addChild(band);
                        look.rowText(inner, win.say(part.name), 10, y + (PART_H - 1) / 2, tableW - 40, 14, RoomsLook.LIGHT);
                        y += PART_H;
                        headed = true;
                    }
                    if (_selKey == 0)
                        _selKey = room.key;
                    if (room.key == _selKey)
                        sel = room;
                    _shownRooms.push(room);
                    _rowTops[String(room.key)] = y;
                    renderRow(room, inner, y, tableW - 12);
                    y += ROW_H;
                }
            }
            look.scrollDone(y);
            var joinable:Object = null;
            for (var j:int = 0; j < win._rooms.length; j++)
                if (win._rooms[j].key == _selKey)
                    joinable = win._rooms[j];
            // A member queues for no room (from no room only): Join, off for
            // a full room and for its own.
            var queuedHere:Boolean = queuedFor(joinable);
            var joinWord:String = queuedHere ? win.say("st_srp_rooms_leave_queue")
                : joinable != null && (joinable.rosterFull || joinable.players >= RoomsLook.seats(joinable)) && win._room == null
                    ? win.say("st_srp_rooms_queue") : win.say("st_srp_rooms_join");
            var made:Array = look.footer(joinable != null ? [[win.say("st_srp_rooms_new"), win.createView.onNew, null], [joinWord, onJoin, joinable]]
                : [[win.say("st_srp_rooms_new"), win.createView.onNew, null]]);
            if (joinable != null && !queuedHere && (!joins(joinable) || !LocalPlayerProfile.mayEnter(joinable.max)))
            {
                made[1].enabled = false;
                // Greyed by a reason (presets.md): the reasons in its tip.
                if (joins(joinable))
                    LocalPlayerProfile.reasonTip(look._content, made[1].x, made[1].y, made[1].width, made[1].height);
            }
            // Making a room: greyed under the maintenance rule.
            if (!LocalPlayerProfile.mayCreate())
            {
                made[0].enabled = false;
                LocalPlayerProfile.reasonTip(look._content, made[0].x, made[0].y, made[0].width, made[0].height);
            }
            renderSide(sel, tableW + 28);
        }

        // A room's row: two lines where a column says two things.
        private function renderRow(room:Object, inner:Sprite, y:int, tw:Number):void
        {
            var on:Boolean = room.key == _selKey;
            var row:Sprite = new Sprite();
            row.y = y;
            row.graphics.beginFill(on ? 0x3C2C10 : 0x000000, on ? 0.6 : 0.01);
            row.graphics.drawRect(0, 0, tw, ROW_H - 1);
            row.graphics.endFill();
            if (on)
            {
                row.graphics.beginFill(RoomsLook.GOLD, 1);
                row.graphics.drawRect(0, 0, 3, ROW_H - 1);
                row.graphics.endFill();
            }
            row.graphics.beginFill(0x1E2830, 1);
            row.graphics.drawRect(0, ROW_H - 1, tw, 1);
            row.graphics.endFill();
            // Our own room (the All rooms tab) in the yellow of a member's
            // Rooms tab.
            var mine:Boolean = win._room != null && room.key == win._room.key;
            // A long name cut to its column, as the members' names are.
            var middle:Number = (ROW_H - 1) / 2;
            // A mission's room is named by its mission, longer than a player's name: it may run into
            // the map's column, where its map alone stands behind it.
            var mission:Boolean = RoomKind.hasMission(room.kind);
            var nameW:Number = (mission ? columnX(1, tw) + columnW(1, tw) / 2 : columnW(0, tw)) - 10;
            var name:TextField = look.rowText(row, "", 10, middle, nameW, 16, mine ? RoomsLook.YELLOW : on ? 0xFFFFFF : RoomsLook.LIGHT);
            RoomsLook.fitName(name, shownName(room), "");
            // The next map and its weather, the mode under them; no card
            // leads alone yet (a tie, no votes): the start draws one.
            var e:Object = win.entry(room.map);
            // A mission's room says its map alone: its mode is its name's first word.
            if (e != null && mission)
            {
                var mapX:Number = Math.max(columnX(1, tw), 10 + name.textWidth + 16);
                look.textBeside(name, win.levelName(e.level), mapX, columnX(2, tw) - 6 - mapX, 14, RoomsLook.LIGHT, "left", 11);
            }
            else if (e != null)
                twoLines(row, 1, tw, win.levelName(e.level) + " · " + win.weatherName(e.weather), RoomsLook.LIGHT,
                    win.modeName(e.mode), RoomsLook.GREY);
            else
                look.textBeside(name, win.say("st_srp_rooms_map_by_vote"), columnX(1, tw), columnW(1, tw), 14, RoomsLook.GREY, "left", 11);
            if (mission)
                look.textBeside(name, sizeText(room), columnX(2, tw), columnW(2, tw), 14, RoomsLook.LIGHT, "left", 11);
            else
                twoLines(row, 2, tw, sizeText(room), RoomsLook.LIGHT, win.say(fillKey(room)), RoomsLook.GREY);
            // Its players, and what a newcomer finds: free places in the
            // match, or the next one.
            twoLines(row, 3, tw, RoomsLook.fill(room, room.players), RoomsLook.LIGHT,
                room.waits ? win.say("st_srp_rooms_next_match") : LocalizationData.format("st_srp_rooms_open_slots", room.open),
                room.waits ? RoomsLook.GOLD : room.open > 0 ? RoomsLook.GREEN : RoomsLook.DIM);
            look.textBeside(name, String(Util.equipmentLevel(room.level)), columnX(4, tw), columnW(4, tw), 16, RoomsLook.LIGHT);
            _stateCells[String(room.key)] = look.textBeside(name, win.phaseText(room), columnX(5, tw), columnW(5, tw), 14,
                room.phase == RoomPhase.IN_MATCH ? RoomsLook.GOLD : room.phase == RoomPhase.VOTE || room.phase == RoomPhase.COUNTDOWN ? RoomsLook.GREEN : RoomsLook.GREY,
                "left", 12);
            row.name = String(room.key);
            look.presses.add(row, onRow);
            inner.addChild(row);
        }

        private function twoLines(row:Sprite, column:int, tw:Number, first:String, firstColour:uint, second:String, secondColour:uint):void
        {
            var middle:Number = (ROW_H - 1) / 2;
            line(row, column, tw, first, middle + FIRST_LINE, 14, firstColour);
            line(row, column, tw, second, middle + SECOND_LINE, 12, secondColour);
        }

        // One of the two: a smaller one stands on the same foot as those of the other columns.
        private function line(row:Sprite, column:int, tw:Number, value:String, middle:Number, size:int, colour:uint):void
        {
            var field:TextField = look.rowText(row, value, columnX(column, tw), middle, columnW(column, tw), size, colour);
            var foot:Number = Letters.footOf(field);
            RoomsLook.fitSize(field, 11);
            Letters.onFoot(field, foot);
        }

        // A mission's room is named by its mission, "Mission · <title>"; any other by its owner.
        private function shownName(room:Object):String
        {
            var offered:Object = RoomKind.hasMission(room.kind) ? win.mission(room.map) : null;
            return offered != null ? win.say("st_srp_rooms_mission") + " · " + offered.title : room.name;
        }

        // Who plays: two teams, a match's players in all where each is alone, or as many as come.
        private function sizeText(room:Object):String
        {
            if (int(room.ownPlayers) > 0)
                return LocalizationData.format("st_srp_pvb_players", room.ownPlayers);
            if (RoomKind.hasMission(room.kind))
                return LocalizationData.format("st_srp_rooms_up_to", room.size);
            if (RoomKind.hasPin(room.kind) && !RoomKind.hasBots(room.kind))
                return LocalizationData.format("st_srp_rooms_up_to", RoomsWire.MEMBERS_MAX);
            return RoomsText.teamSize(room.size);
        }

        private function fillKey(room:Object):String
        {
            return !RoomKind.isPrivate(room.kind) ? "st_srp_rooms_size_fill"
                : RoomKind.hasBots(room.kind) ? "st_srp_rooms_size_bots" : "st_srp_rooms_size_people";
        }

        // The table's columns (name, map and mode, size, players, level, state) as shares of its
        // width: each as wide as its texts are in every language, the name the rest (cut to it).
        private static const COLS:Array = [0, 0.163, 0.475, 0.641, 0.774, 0.859, 1];

        private static function columnX(c:int, w:Number):Number
        {
            return w * COLS[c];
        }

        // A column's texts' width, a gap before the next.
        private static function columnW(c:int, w:Number):Number
        {
            return w * (COLS[c + 1] - COLS[c]) - 6;
        }

        // The room chosen: its next map's render, what it is, and JOIN. One
        // layout whether a map is known or not (a vote with no card ahead
        // alone, or a room before its vote, has none): the render's place
        // and the two lines under it are kept, so nothing moves as votes come.
        private function renderSide(room:Object, x:Number):void
        {
            var panel:Shape = new Shape();
            panel.graphics.lineStyle(1, 0x26323C);
            panel.graphics.beginFill(0x080C10, 0.78);
            panel.graphics.drawRect(x, 52, SIDE_W, look._h - RoomsLook.FOOT_H - 60);
            panel.graphics.endFill();
            look._content.addChild(panel);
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
            var above:Number = 12 + 30 + 48 + facts.length * FACT_H + (RoomKind.hasPin(room.kind) ? 36 : 0) + 10;
            var need:int = memberRows(room) * 18;
            var picH:int = 150 - int(Math.max(0, Math.min(60, need - (bottom - 52 - 150 - above))));
            if (e != null)
            {
                // Made (and kept) at its full height, its middle shown: one
                // render a map and weather, whatever the room's players.
                // (A mask over a Sprite, as scrollBox's.)
                var crop:Shape = new Shape();
                crop.graphics.beginFill(0x000000, 1);
                crop.graphics.drawRect(x, 52, SIDE_W, picH);
                crop.graphics.endFill();
                look._content.addChild(crop);
                var framed:Sprite = new Sprite();
                var pic:Bitmap = look.mapRender(e.level, e.weather, SIDE_W, 150);
                pic.x = x;
                pic.y = 52 - int((150 - picH) / 2);
                framed.addChild(pic);
                look._content.addChild(framed);
                framed.mask = crop;
            }
            else
            {
                // No map yet: the render's place, empty, at its size.
                var empty:Shape = new Shape();
                empty.graphics.lineStyle(1, 0x26323C);
                empty.graphics.beginFill(0x05080B, 1);
                empty.graphics.drawRect(x, 52, SIDE_W, picH);
                empty.graphics.endFill();
                look._content.addChild(empty);
            }
            var y:Number = 52 + picH + 12;
            var title:TextField = look.text(look._content, "", x + 16, y, SIDE_W - 32, 20, 0xFFFFFF);
            RoomsLook.fitName(title, shownName(room), "");
            y += 30;
            if (e != null)
            {
                // The map and its weather, the mode under them (the three
                // are too long for one line in most languages).
                look.text(look._content, win.levelName(e.level) + " · " + win.weatherName(e.weather), x + 16, y, SIDE_W - 32, 15,
                    RoomsLook.GREY);
                if (!RoomKind.hasMission(room.kind))
                    look.text(look._content, win.modeName(e.mode), x + 16, y + 20, SIDE_W - 32, 15, RoomsLook.GREY);
            }
            else
                look.text(look._content, win.say("st_srp_rooms_map_by_vote"), x + 16, y, SIDE_W - 32, 15, RoomsLook.GREY);
            y += 48;
            for (var i:int = 0; i < facts.length; i++)
            {
                var fact:TextField = look.rowText(look._content, facts[i][0], x + 16, y + 12, 140, 15, RoomsLook.DIM);
                var cell:TextField = look.textBeside(fact, facts[i][1], x + 160, SIDE_W - 176, 15, RoomsLook.LIGHT);
                if (i == facts.length - 1)
                    _stateCells["side"] = cell;
                y += FACT_H;
            }
            if (RoomKind.hasPin(room.kind))
            {
                y += 6;
                var pinRow:Number = y + RoomsLook.INPUT_H / 2;
                look.rowText(look._content, win.say("st_srp_rooms_pin"), x + 16, pinRow, 60, 15, RoomsLook.DIM);
                _joinPin = look.input(look._content, x + 160, pinRow, _pinText);
                pinAsked(room);
                y += RoomsLook.INPUT_H + 6;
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
                    look.botSlot(box, x + 30, y + rowH / 2, colW - 30, size, room.phase == RoomPhase.IN_MATCH);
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
            var middle:Number = rowH / 2;
            var nameX:Number = 30;
            if (m.fit != RoomFit.YES)
            {
                look.unfitMark(row, 37, middle, Math.min(6, middle - 1), size - 2);
                nameX = 46;
            }
            // A squad's icon after the name: the name gives it its room.
            var iconW:Number = m.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var nameField:TextField = look.rowText(row, "", nameX, middle, w - nameX - iconW, size, RoomsLook.memberColour(m));
            RoomsLook.fitName(nameField, m.name, "");
            // The level in its own column, right-aligned: never under the name.
            look.textBeside(nameField, String(Util.equipmentLevel(m.gear)), 4, 22, size - 1, m.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.DIM, "right");
            look.squadIcon(row, nameField, m.squad, m.squad == RoomsLook.ourSquad(win._seen.members), Math.min(14, rowH - 4));
            _listHits.push({"control": row, "name": m.name, "how": LobbyMenu.PLAYER_INFO_BY_ACCOUNT,
                "player": m.account});
        }

        // The list's times, written into its cells as drawn.
        internal function listTimes():void
        {
            for (var i:int = 0; i < win._rooms.length; i++)
            {
                var room:Object = win._rooms[i];
                var cell:TextField = _stateCells[String(room.key)] as TextField;
                if (cell != null)
                    cell.text = win.phaseText(room);
                if (room.key == _selKey && _stateCells["side"] != null)
                    TextField(_stateCells["side"]).text = win.phaseText(room);
            }
        }

        // A row pressed: chosen; pressed again within 450 ms, joined (as
        // Join, Queue for a full room).
        private function onRow(row:Sprite):void
        {
            var key:int = int(row.name);
            RoomsLook.clickSound();
            var now:int = getTimer();
            if (key == _rowKey && now - _rowAt < 450)
            {
                _rowAt = 0;
                joinRoom(chosenRoom());
                return;
            }
            _rowKey = key;
            _rowAt = now;
            _selKey = key;
            win.render();
            win.askMembers(false);
        }

        internal function chosenRoom():Object
        {
            for (var i:int = 0; i < win._rooms.length; i++)
                if (win._rooms[i].key == _selKey)
                    return win._rooms[i];
            return null;
        }

        // LobbyChatTab can focus either the input or its inner field. Both own
        // the key even when empty. Only the list's PIN accepts room shortcuts.
        private function editingElsewhere(control:Object):Boolean
        {
            return control is TextInput || (control is TextField && control != _joinPin);
        }

        // Enter joins the chosen room. Up and Down change the selection.
        internal function onKey(e:KeyboardEvent):void
        {
            try
            {
                if (!win._shown || win._view != "list" || (e.keyCode != Keyboard.ENTER && e.keyCode != Keyboard.UP && e.keyCode != Keyboard.DOWN)
                    || win.resultsUp())
                    return;
                if (editingElsewhere(e.target) || (win.stage != null && editingElsewhere(win.stage.focus)))
                    return;
                if (e.keyCode == Keyboard.ENTER)
                {
                    joinRoom(chosenRoom());
                    return;
                }
                var at:int = -1;
                for (var i:int = 0; i < _shownRooms.length; i++)
                    if (_shownRooms[i].key == _selKey)
                        at = i;
                var next:int = Math.max(0, Math.min(_shownRooms.length - 1, at + (e.keyCode == Keyboard.DOWN ? 1 : -1)));
                if (_shownRooms.length == 0 || next == at)
                    return;
                _selKey = _shownRooms[next].key;
                // Its row in the scrolled box's view, the first one's with its part's head.
                var top:Number = next == 0 ? 0 : _rowTops[String(_selKey)];
                if (top < look._scrollPx)
                    look._scrollPx = top;
                else if (top + ROW_H > look._scrollPx + look._scrollViewH)
                    look._scrollPx = top + ROW_H - look._scrollViewH;
                RoomsLook.clickSound();
                win.render();
                win.askMembers(false);
            }
            catch (err:Error)
            {
            }
        }

        private function onJoin(e:Event):void
        {
            var room:Object = e.currentTarget.data;
            if (room == null || win._steps.length > 0)
                return;
            win.busy(e);
            if (queuedFor(room))
                win.leaveQueue();
            else
                joinRoom(room);
        }

        private function queuedFor(room:Object):Boolean
        {
            return room != null && win._room == null && win._queueKey == room.key;
        }

        // Whether Join takes us there: a member (the All rooms tab) not into
        // its own room, nor a full one (its queue is from no room only).
        private function joins(room:Object):Boolean
        {
            return win._room == null || (room.key != win._room.key && !room.rosterFull && room.players < RoomsLook.seats(room));
        }

        // Join (or Queue for a full room) as the button does; the PIN typed
        // goes first. A member joining another room leaves its own (the
        // server's, as Leave). A join (or queue) asks first whether it offers
        // one of our kit presets (presets.md; RoomsWindow.askOffer), then
        // comes back with `preset`: 0 none, else put on before the join (or
        // queue: the server's PRESET joins a room with places, else queues).
        // Greyed by a reason (presets.md) unless the popup can offer a
        // loadout that can play (mayEnter).
        private function joinRoom(room:Object, preset:int = -1):void
        {
            // A Join of the player's own: no longer the window Play opened.
            win._openedByPlayAt = 0;
            if (room == null || win._steps.length > 0 || !joins(room) || !LocalPlayerProfile.mayEnter(room.max))
                return;
            win._busyAt = getTimer();
            win._stepsAt = win._busyAt;
            // A full room: wait in its queue (the server joins one a place
            // has freed for meanwhile).
            var start:int = room.rosterFull || room.players >= RoomsLook.seats(room) ? RoomsWire.QUEUE : RoomsWire.JOIN;
            win._code = RoomCode.NONE;
            win._steps = [];
            var typed:String = _joinPin != null ? _joinPin.text : _pinText;
            if (RoomKind.hasPin(room.kind) && typed.length != RoomsWire.PIN_DIGITS)
            {
                win.pinRefused();
                return;
            }
            if (preset < 0)
            {
                win.askOffer(room);
                return;
            }
            var at:int = start + room.key;
            if (preset > 0)
                at = RoomsWire.PRESET + (preset - 1) * RoomsWire.PRESET_STEP + room.key;
            if (RoomKind.hasPin(room.kind))
            {
                win._steps.push(at);
                win.ask(RoomsWire.PIN + int(typed), 1);
            }
            else
            {
                win.ask(at, 1);
            }
            win._fastUntil = getTimer() + 5000;
        }

        // The join of `room` after its preset offer (RoomsWindow.takeOffer).
        internal function joinWith(room:Object, preset:int):void
        {
            joinRoom(room, preset);
        }

        // A friend's room (RoomsWindow.joinFriend; `room`: {key, players,
        // size, pin}): chosen and joined as Join does; one with a PIN chosen,
        // its PIN field given the keys (typed, then Join).
        internal function joinFriend(room:Object):void
        {
            _selKey = int(room.key);
            look._scrollPx = 0;
            if (RoomKind.hasPin(room.kind))
            {
                _pinFor = _selKey;
                _pinForAt = getTimer();
                _pinText = "";
                if (_joinPin != null)
                    _joinPin.text = "";
                win.askList();
                win.render();
                return;
            }
            win.render();
            joinRoom(room);
        }

        // The PIN field of the friend's room drawn: typed in first.
        private function pinAsked(room:Object):void
        {
            if (_pinFor == 0 || room.key != _pinFor || _joinPin == null)
                return;
            if (getTimer() - _pinForAt > 3000)
            {
                _pinFor = 0;
                return;
            }
            FocusManager.setFocus(_joinPin);
        }
    }
}
