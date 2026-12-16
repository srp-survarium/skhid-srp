package survarium.rooms
{
    import flash.display.Bitmap;
    import survarium.Util;
    import flash.display.Sprite;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import survarium.constants.RoomFit;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.data.LocalizationData;

    // The left side of the journal keeps the room's status and actions
    // fixed while the ballot and both teams change on the right.
    public class RoomsRoom extends RoomSession
    {
        private var ui:RoomDetails;

        public function RoomsRoom(win:RoomsWindow)
        {
            super(win);
            ui = new RoomDetails(look);
        }

        internal function render():void
        {
            var room:Object = win._room;
            status(room);
            ballot(room);
            roster(room);
        }

        private function status(room:Object):void
        {
            var host:Sprite = look._content;
            ui.label(host,win.say("st_srp_rooms_room") + " " + room.key,23,77,278,23,RoomsLook.LIGHT,"center");
            var facts:Array = [win.say("st_srp_rooms_level") + " " + Util.equipmentLevel(room.level)];
            if (!RoomKind.isPrivate(room.kind) && room.level != room.max)
                facts.push(win.say("st_srp_rooms_max") + " " + win.levelText(room.max));
            ui.label(host,facts.join("   ·   "),23,112,278,17,RoomsLook.GREY,"center");
            var kind:Array = RoomKind.marks(room.kind);
            if (!RoomKind.isPrivate(room.kind))
                kind.push(LocalizationData.format("st_srp_pvb_team_size",room.size,room.size));
            ui.label(host,kind.join("   ·   "),23,142,278,16,RoomsLook.GOLD,"center");

            ui.plate(host,new RoomInset(),18,192,286,118);
            _bannerLabel = look.text(host,"",23,211,278,18,RoomsLook.GREY,"center");
            _banner = look.text(host,"",23,239,278,39,RoomsLook.GOLD,"center");
            _bannerHint = look.text(host,"",23,332,278,17,RoomsLook.LIGHT,"center");
            _bannerHint.wordWrap = _bannerHint.multiline = true;
            _bannerHint.height = 111;
            _bannerMap = look.text(host,"",23,447,278,16,RoomsLook.GOLD,"center");
            banner();
            RoomsLook.fitSize(_bannerLabel,13);
            var y:int = 651;
            look.button(host,win.say("st_srp_rooms_leave"),24,y,273,onLeave);
            if (startsByOwner())
                look.button(host,win.say("st_srp_rooms_start_match"),24,y -= 42,273,onStart,null,34,true);
            if (room.joinIn >= 0)
                look.button(host,win.say("st_srp_rooms_join_match"),24,y -= 42,273,onJoinMatch,null,34,true);
            if (room.switchTo)
            {
                var to:Object = room.switchTo;
                look.button(host,win.say("st_srp_rooms_switch_to"),24,y -= 42,273,onSwitch,to);
                ui.label(host,LocalizationData.format("st_srp_rooms_switch_why",Util.equipmentLevel(to.max)),22,y - 55,278,16,RoomsLook.GOLD,"center");
                ui.label(host,LocalizationData.format("st_srp_rooms_switch_who",to.name,to.players + " / " + to.size * 2),
                    22,y - 31,278,15,RoomsLook.GREY,"center");
            }
        }

        private function ballot(room:Object):void
        {
            var host:Sprite = look._content;
            var grid:Boolean = room.mixed ? room.botCards > 0 : room.cards.length > 4;
            ui.label(host,win.say("st_srp_rooms_vote"),328,63,900,20,RoomsLook.LIGHT,"center");
            for (var i:int = 0; i < room.cards.length; ++i)
            {
                // In mixed rooms the human games come first on screen.
                // Keep the server's card index for the actual vote.
                var slot:int = !room.mixed ? i : i < room.botCards ? i + 4 : i - room.botCards;
                var cell:Sprite = ui.group(host,334 + slot % 4 * 225,99 + int(slot / 4) * 126);
                voteCard(cell,room,room.cards[i],i,grid);
            }
        }

        private function voteCard(cell:Sprite, room:Object, card:Object, index:int, grid:Boolean):void
        {
            var next:Boolean = room.phase == RoomPhase.COUNTDOWN && card.map == room.next;
            var selected:Boolean = card.mine || next;
            // Let the maps sit on the journal. Only the player's choice
            // and the map under the cursor need a separate background.
            var height:int = grid ? 114 : 240;
            var face:RoomInset = new RoomInset();
            ui.plate(cell,face,0,0,212,height);
            face.visible = selected;
            if (selected) ui.plate(cell,new PerkHighlight(),0,0,212,height);
            if (room.phase == RoomPhase.COUNTDOWN && !next) cell.alpha = .5;
            var entry:Object = win.entry(card.map);
            if (entry)
            {
                var mode:int = card.mode != 0 ? card.mode : entry.mode;
                var image:Bitmap = look.mapRender(entry.level,entry.weather,grid ? 66 : 196,grid ? 66 : 114,2,.4);
                image.x = image.y = 8;
                cell.addChild(image);
                var left:int = grid ? 82 : 8;
                var weather:String = win.weatherName(entry.weather);
                if (room.mixed) weather += "   ·   " + (index < room.botCards ? win.say("st_srp_rooms_bots") : "PvP");
                // Keep the part after the colon legible. The variants
                // of Protective device all begin with the same words.
                var title:TextField = look.text(cell,"",left,grid ? 8 : 161,204 - left,grid ? 15 : 16,RoomsLook.GREY);
                title.multiline = title.wordWrap = true;
                title.height = 43;
                title.text = win.modeName(mode);
                var format:TextFormat = title.defaultTextFormat;
                while (title.numLines > 2 && int(format.size) > 12)
                {
                    format.size = int(format.size) - 1;
                    title.setTextFormat(format);
                }
                title.y += Math.round((39 - title.textHeight) / 2);
                ui.label(cell,next ? win.say("st_srp_rooms_next_map") : weather,left,grid ? 51 : 207,
                    204 - left,14,next ? RoomsLook.GOLD : RoomsLook.DIM);
            }
            var nameY:int = grid ? 80 : 132;
            if (card.mine) ui.tick(cell,true,8,nameY + 3);
            var nameX:int = card.mine ? 33 : 8;
            if (entry)
            {
                var name:TextField = ui.label(cell,win.levelName(entry.level),nameX,nameY,
                    (card.votes ? 172 : 204) - nameX,17,selected ? RoomsLook.GOLD : RoomsLook.LIGHT);
                if (card.votes)
                    ui.label(cell,"(" + card.votes + ")",Math.ceil(name.x + name.textWidth) + 7,
                        nameY + 1,32,16,selected ? RoomsLook.GOLD : RoomsLook.GREY);
            }
            var hit:Sprite = ui.target(cell,212,height);
            ui.action(hit,String(index),onVote);
            if (!selected && room.phase != RoomPhase.COUNTDOWN)
            {
                face.alpha = .65;
                hit.addEventListener(MouseEvent.ROLL_OVER,function(e:MouseEvent):void { face.visible = true; });
                hit.addEventListener(MouseEvent.ROLL_OUT,function(e:MouseEvent):void { face.visible = false; });
            }
        }

        private function roster(room:Object):void
        {
            var host:Sprite = look._content;
            var teams:Boolean = RoomKind.isPrivate(room.kind) && room.teams != null;
            var population:String = win.say("st_srp_rooms_players");
            if (!teams || room.phase != RoomPhase.WAITING) population += "   " + RoomsLook.fill(room,room.members.length);
            ui.label(host,population,330,349,teams ? 258 : 900,19,RoomsLook.LIGHT,teams ? "left" : "center");
            if (teams)
            {
                var hint:String = !room.owner ? "st_srp_rooms_teams_member"
                    : startsByOwner() ? "st_srp_rooms_teams_owner" : "st_srp_rooms_teams_later";
                ui.label(host,win.say(hint),593,353,636,15,RoomsLook.GREY,"right");
            }
            var seats:int = room.size;
            var columns:Array = [[],[]];
            for (var i:int = 0; i < room.members.length; ++i)
                columns[teams ? teamOf(i) : i % 2].push(i);
            var occupied:int = RoomsLook.occupied(room,room.members.length);
            for (var side:int = 0; side < 2; ++side)
            {
                var column:Sprite = ui.group(host,327 + 454 * side,379);
                var members:Array = columns[side];
                var top:int = teams ? 36 : 0;
                var rowH:int = Math.min(37,int((311 - top) / seats));
                if (teams)
                {
                    var team:String = win.say(side == 0 ? "st_srp_rooms_team_1" : "st_srp_rooms_team_2");
                    ui.label(column,team + "   " + members.length + " / " + seats,0,1,446,19,RoomsLook.GOLD,"center");
                }
                // Public rosters read across the two columns. An open
                // place is a count, never a repeated row of empty controls.
                var used:int = teams ? members.length : int((occupied + 1 - side) / 2);
                for (var j:int = 0; j < used; ++j)
                {
                    var mine:Boolean = j < members.length && room.members[members[j]].me;
                    var row:Sprite = mine ? ui.strip(column,0,top + j * rowH,446,rowH,true)
                        : ui.group(column,0,top + j * rowH);
                    if (j < members.length)
                        player(row,room,members[j],rowH,teams && startsByOwner() ? (side ? "«" : "»") : null);
                    else
                        look.botSlot(row,51,int((rowH - 20) / 2),375,16,room.phase == RoomPhase.IN_MATCH);
                }
                if (teams && used < seats)
                    ui.label(column,LocalizationData.format("st_srp_rooms_open_slots",seats - used),51,
                        top + used * rowH + 4,365,15,RoomsLook.DIM);
            }
        }

        private function player(row:Sprite, room:Object, m:int, h:int, move:String):void
        {
            var member:Object = room.members[m];
            _roomHits.push({control:row,name:member.name,place:m,how:LobbyMenu.PLAYER_INFO_BY_ROOM_PLACE,
                player:m + RoomsWire.MEMBERS_MAX * (int(room.serial) % RoomsWire.KICK_CHECKS)});
            var y:int = int((h - 22) / 2);
            ui.label(row,String(Util.equipmentLevel(member.gear)),8,y,31,16,member.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.GREY,"right");
            var left:int = 51;
            if (member.fit != RoomFit.YES)
            {
                ui.label(row,"!",48,y - 1,16,18,RoomsLook.RED,"center");
                left = 69;
            }
            var iconW:int = member.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var right:int = room.owner && RoomKind.isPrivate(room.kind) ? 375 : 432;
            var label:TextField = look.text(row,"",left,y,right - left - iconW,17,RoomsLook.memberColour(member));
            var owner:String = member.owner && RoomKind.isPrivate(room.kind) ? "  (" + win.say("st_srp_rooms_owner_tag") + ")" : "";
            RoomsLook.fitName(label,member.name,owner);
            look.squadIcon(row,label,member.squad,member.squad == RoomsLook.ourSquad(room.members),17);
            if (room.owner && RoomKind.isPrivate(room.kind) && !member.me)
            {
                var kick:Sprite = ui.group(row,414,int((h - 25) / 2));
                ui.plate(kick,new ButtonCloseWindow2(),0,0,25,25);
                ui.action(kick,"×" + m,removePlayer);
            }
            if (move)
            {
                var swap:Sprite = ui.strip(row,380,int((h - 26) / 2),29,26,false);
                ui.label(swap,move,0,-1,29,20,RoomsLook.GOLD,"center");
                ui.action(swap,move + m,movePlayer);
            }
        }

        private function removePlayer(e:MouseEvent):void
        {
            RoomsLook.clickSound();
            onKickAt(int(e.currentTarget.name.substr(1)));
        }

        private function movePlayer(e:MouseEvent):void
        {
            RoomsLook.clickSound();
            onMoveAt(int(e.currentTarget.name.substr(1)));
        }
    }
}
