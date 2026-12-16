package survarium.rooms
{
    import flash.display.Bitmap;
    import survarium.Util;
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.events.MouseEvent;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import survarium.constants.RoomCode;
    import survarium.constants.RoomFit;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.data.LocalizationData;
    import survarium.player.LocalPlayerProfile;

    // Browse the compact ranking list before joining. From a room, the
    // same journal rows share a fixed two-page frame with the ballot.
    public class RoomsList extends RoomDirectory
    {
        private static const TOP:int = 111;
        // In the journal the selected room's members occupy the left leaf.
        // The list remains in place while the roster arrives asynchronously.
        private function get left():int { return win.inRoom ? 332 : 34; }
        private function get span():int { return win.inRoom ? 890 : 752; }
        private function get stateX():int { return win.inRoom ? 417 : 336; }
        private function get playersX():int { return span - 173; }
        private static const MEMBER_H:int = 22;
        private var ui:RoomDetails;

        public function RoomsList(win:RoomsWindow)
        {
            super(win);
            ui = new RoomDetails(look);
        }

        private function get listHeight():int
        {
            if (win.inRoom) return 6 * RoomsSkin.LIST_ROW;
            return Math.max(1,Math.min(4,win._rooms.length)) * RoomsSkin.LIST_ROW;
        }

        private function rosterHeight(count:int):int
        {
            return count ? 12 + Math.ceil(count / 2) * MEMBER_H : 0;
        }

        private function get occupied():int
        {
            var room:Object = chosenRoom();
            if (room == null || win._seen == null || win._seen.key != room.key) return 0;
            return RoomsLook.occupied(room,win._seen.members.length);
        }

        internal function get height():int
        {
            return TOP + listHeight + rosterHeight(occupied) + 85;
        }

        internal function get reserve():int
        {
            var largest:int = occupied;
            for each (var room:Object in win._rooms)
                largest = Math.max(largest,RoomsLook.occupied(room,room.players));
            return TOP + listHeight + rosterHeight(largest) + 85;
        }

        internal function render():void
        {
            var host:Sprite = look._content;
            var selected:Object = chosenRoom();
            var view:Sprite = look.scrollBox(left,TOP,span,listHeight);
            if (win._rooms.length)
            {
                ui.label(host,win.say("st_srp_rooms_name"),left+19,70,294,19,RoomsLook.GOLD);
                ui.label(host,win.say("st_srp_rooms_state"),left+stateX,70,235,19,RoomsLook.GOLD);
                ui.label(host,win.say("st_srp_rooms_players"),left+playersX,70,165,19,RoomsLook.GOLD,"center");
                for (var i:int = 0; i < win._rooms.length; i++)
                    card(view,win._rooms[i],i * RoomsSkin.LIST_ROW);
            }
            else
            {
                var hint:String = win.playLit() ? "st_srp_rooms_none" : LocalPlayerProfile.mayCreate()
                    ? "st_srp_rooms_none_no_play" : "st_srp_rooms_none_quiet";
                ui.label(host,win.say(hint),left+5,70,span-10,18,RoomsLook.GREY,"center");
            }
            look.scrollDone(win._rooms.length * RoomsSkin.LIST_ROW);
            if (win.inRoom)
            {
                if (selected)
                {
                    ui.label(host,selected.name,18,70,284,22,RoomsLook.LIGHT,"center");
                    ui.label(host,limits(selected),18,99,284,16,RoomsLook.GREY,"center");
                    ui.label(host,win.say("st_srp_rooms_players") + "   " + RoomsLook.fill(selected,selected.players),
                        21,144,277,18,RoomsLook.GOLD,"center");
                    look.line(host,24,176,272);
                }
                _membersBox = ui.group(host,22,185);
            }
            else _membersBox = ui.group(host,left,TOP + listHeight + 8);
            drawMembers();
            var pin:Boolean = selected && RoomKind.hasPin(selected.kind);
            var y:int = look._h - 53;
            var footerLeft:int = win.inRoom ? left : 216;
            var pinX:int = look._w - 289;
            if (pin)
            {
                ui.label(host,win.say("st_srp_rooms_pin"),pinX - 71,y,62,17,RoomsLook.LIGHT,"right");
                _joinPin = look.input(host,pinX,y,_pinText);
                pinAsked(selected);
            }
            if (win._code != RoomCode.NONE || win._queueKey)
                notice(y + 1,footerLeft,(pin ? pinX - 74 : look._w - 215) - footerLeft);
            else if (selected && !pin && win.entry(selected.map) == null)
                ui.label(host,win.say("st_srp_rooms_map_by_vote"),footerLeft,y,look._w - 215 - footerLeft,16,RoomsLook.GREY,"center");
            actions();
        }

        // Clip the journal texture at the row height. Preserve its grain
        // and edge proportions instead of stretching an individual button.
        private function face(row:Sprite, selected:Boolean):DisplayObject
        {
            var art:Sprite = selected ? new RoomMap() : new RoomChoice();
            art.scrollRect = new Rectangle(0,0,910,102);
            art.scaleX = span / 910;
            art.scaleY = 752 / 910;
            row.addChild(art);
            return art;
        }

        private function card(host:Sprite, room:Object, y:int):void
        {
            var selected:Boolean = room.key == _selKey;
            var mine:Boolean = win._room && win._room.key == room.key;
            var row:Sprite = new Sprite();
            row.y = y;
            face(row,selected);
            if (!selected)
            {
                var glow:DisplayObject = face(row,true);
                glow.alpha = .53;
                glow.visible = false;
                row.addEventListener(MouseEvent.ROLL_OVER,function(e:MouseEvent):void { glow.visible = true; });
                row.addEventListener(MouseEvent.ROLL_OUT,function(e:MouseEvent):void { glow.visible = false; });
            }
            var entry:Object = win.entry(room.map);
            var nameW:int = stateX - (entry ? 158 : 33);
            var colour:uint = mine ? RoomsLook.YELLOW : selected ? RoomsLook.GOLD : RoomsLook.LIGHT;
            ui.label(row,room.name,18,12,nameW,23,colour);
            ui.label(row,limits(room),18,46,nameW,16,RoomsLook.GREY);
            var stateColour:uint = room.phase == RoomPhase.IN_MATCH ? RoomsLook.GOLD :
                room.phase == RoomPhase.WAITING ? RoomsLook.LIGHT : RoomsLook.GREEN;
            _stateCells[String(room.key)] = ui.label(row,win.phaseText(room),stateX,entry ? 6 : 25,239,19,stateColour);
            if (entry)
            {
                var image:Bitmap = look.mapRender(entry.level,entry.weather,116,65,2);
                image.x = stateX - 131;
                image.y = 10;
                row.addChild(image);
                ui.label(row,win.levelName(entry.level) + "  ·  " + win.weatherName(entry.weather),
                    stateX,32,237,16,RoomsLook.LIGHT);
                ui.label(row,win.modeName(entry.mode),stateX,53,237,15,RoomsLook.GREY);
            }
            ui.label(row,RoomsLook.fill(room,room.players),playersX,13,165,22,RoomsLook.LIGHT,"center");
            ui.label(row,LocalizationData.format("st_srp_rooms_open_slots",room.free),playersX,45,165,16,
                room.free > 0 ? RoomsLook.GREEN : RoomsLook.DIM,"center");
            attachRow(host,row,room);
        }

        private function limits(room:Object):String
        {
            var info:Array = RoomKind.marks(room.kind);
            var level:String = win.say("st_srp_rooms_level") + " ";
            if (room.level && room.level != room.max && room.name != level + Util.equipmentLevel(room.level))
                info.push(level + Util.equipmentLevel(room.level));
            if (!RoomKind.isPrivate(room.kind) && room.max && room.name != level + win.levelText(room.max))
                info.push(win.say("st_srp_rooms_max") + " " + win.levelText(room.max));
            if (!info.length)
                info.push(LocalizationData.format("st_srp_pvb_team_size",room.size,room.size));
            return info.join("  ·  ");
        }

        // S1;G is asynchronous. A changed roster size refits the panel,
        // keeping the room cards fixed and preserving the scroll position.
        internal function drawMembers():void
        {
            if (win._view != "list" || !_membersBox) return;
            if (!win.inRoom && height != look._h)
            {
                win.render();
                return;
            }
            _listHits = [];
            while (_membersBox.numChildren) _membersBox.removeChildAt(0);
            var n:int = occupied;
            if (!n) return;
            var rows:int = win.inRoom ? n : Math.ceil(n / 2);
            var room:Object = chosenRoom();
            var members:Array = win._seen.members;
            var squad:int = RoomsLook.ourSquad(members);
            for (var i:int = 0; i < n; ++i)
            {
                var x:int = int(i / rows) * 377;
                var y:int = (i % rows) * MEMBER_H;
                if (i < members.length) member(members[i],x,y,squad);
                else look.botSlot(_membersBox,x+40,y,win.inRoom ? 230 : 310,16,room.phase == RoomPhase.IN_MATCH);
            }
        }

        private function member(player:Object, x:int, y:int, squad:int):void
        {
            var row:Sprite = ui.group(_membersBox,x,y);
            var invalid:Boolean = player.fit != RoomFit.YES;
            var nameX:int = invalid ? 57 : 40;
            ui.label(row,String(Util.equipmentLevel(player.gear)),6,0,26,15,player.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.DIM,"right");
            if (invalid) ui.label(row,"!",34,-1,18,16,RoomsLook.RED,"center");
            var iconW:int = player.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var field:TextField = look.text(row,"",nameX,-1,(win.inRoom ? 274 : 362) - nameX - iconW,16,RoomsLook.memberColour(player));
            RoomsLook.fitName(field,player.name,"");
            look.squadIcon(row,field,player.squad,player.squad == squad,15);
            _listHits.push({control:row,name:player.name,how:LobbyMenu.PLAYER_INFO_BY_ACCOUNT,player:player.account});
        }
    }
}
