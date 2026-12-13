package survarium.rooms
{
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.constants.RoomCode;
    import survarium.constants.RoomFit;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.constants.UiSound;
    import survarium.data.LocalizationData;

    // The asker's room, after the design: what it is, the banner with the
    // countdown, the vote (always there) and the members, each place of the
    // room a slot; Leave, Join match, and Switch room to one of a lower max
    // level that takes us.
    public class RoomsRoom
    {
        // The vote's alert: the game's (UiSound.INVITE, its important
        // message's), not the match's own start (UiSound.MATCH_FOUND), the owner's; once a vote, when 10 s
        // or less are left of it (the vote runs until the match starts, the
        // owner's of 2026-10-19), also with the window hidden.
        private static const ALERT_SECS:int = 10;
        // A private room's team names and counts over its rows, and the width
        // of a row's small buttons (move, kick).
        private static const TEAM_HEAD:int = 20;
        private static const CHIP_W:int = 22;
        // The vote cards' gap, and the smallest sizes a card's map name and
        // mode tag shrink to before a name too long is cut (a narrower card
        // since the fourth: "Stacja Radarowa "Vostok" (v0.21)").
        private static const CARD_GAP:int = 14;
        private static const CARD_NAME_SMALLEST:int = 14;
        private static const CARD_MODE_SMALLEST:int = 10;
        // The cards a row holds, and the gap between two rows of them.
        private static const CARD_COLUMNS:int = 4;
        private static const CARD_ROW_GAP:int = 10;
        // Where a card cuts its map's picture, of the picture's height: a
        // little above its middle, so the skyline stays.
        private static const CARD_PICTURE_TOP:Number = 0.4;
        // The chosen card's "NEXT MAP" label's line, under the mode tag (10 to 34).
        private static const NEXT_MAP_Y:int = 40;

        private var win:RoomsWindow;
        private var look:RoomsLook;
        private var _banner:TextField;
        private var _bannerLabel:TextField;
        private var _bannerHint:TextField;
        // In its match: the map and mode it is played on, under the hint.
        private var _bannerMap:TextField;
        internal var _alerted:Boolean = false;
        // A right-click on a member: the game's right-click menu with "Show
        // player's information" (LobbyMenu.showPlayerInfoMenu, the
        // player-gear feature), naming the member by its place in our room's
        // state and its serial (as a kick does).
        internal var _roomHits:Array = [];

        public function RoomsRoom(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        // The asker's room, after the design: what it is, the banner with the
        // countdown, the vote (always there) and the members, each place of
        // the room a slot.
        internal function render():void
        {
            var room:Object = win._room;
            // A private room has no size or max level of its own (the owner's
            // of 2026-10-26).
            var info:String = win.say("st_srp_rooms_level") + " " + String(room.level)
                + (RoomKind.isPrivate(room.kind) ? "" : "  ·  " + win.say("st_srp_rooms_max") + " " + win.levelText(room.max) + "  ·  " + room.size + " v " + room.size)
                + [""].concat(RoomKind.marks(room.kind)).join("  ·  ");
            look.text(look._content, info, 16, 50, look._w - 32, 15, RoomsLook.GREY);
            // The banner: the phase and its time.
            var band:Shape = new Shape();
            band.graphics.beginFill(room.phase == RoomPhase.WAITING ? 0x0A0E12 : 0x3C280C, 0.85);
            band.graphics.drawRect(1, 76, look._w - 2, 50);
            band.graphics.endFill();
            look._content.addChild(band);
            _bannerLabel = look.text(look._content, "", 16, 90, 300, 15, RoomsLook.GREY);
            _banner = look.text(look._content, "", 260, 82, 200, 30, room.phase == RoomPhase.WAITING ? RoomsLook.LIGHT : RoomsLook.GOLD);
            // In its match: the hint higher, the match's map and mode under it.
            var playing:Boolean = room.phase == RoomPhase.IN_MATCH;
            _bannerHint = look.text(look._content, "", 440, playing ? 81 : 91, look._w - 456, 15, RoomsLook.GREY);
            _bannerMap = look.text(look._content, "", 440, 101, look._w - 456, 13, RoomsLook.LIGHT);
            banner();
            var y:Number = 140;
            look.text(look._content, win.say("st_srp_rooms_vote").toUpperCase(), 16, y, 400, 16, RoomsLook.LIGHT);
            y += 28;
            // The cards four a row across the window (the owner's of 2026-11-26:
            // four; a vote of more, the lobby's own room's eight, the owner's of
            // 2026-12-08: in rows of four, each lower, its texts smaller).
            var rows:int = Math.max(1, Math.ceil(room.cards.length / CARD_COLUMNS));
            var compact:Boolean = rows > 1;
            var cw:int = int((look._w - 32 - (CARD_COLUMNS - 1) * CARD_GAP) / CARD_COLUMNS);
            // A private room's teams take a line more under the cards.
            var area:int = Math.min(190, int((look._h - y) * 0.48)) - (RoomKind.isPrivate(room.kind) && room.teams != null ? TEAM_HEAD : 0);
            var ch:int = int((area - (rows - 1) * CARD_ROW_GAP) / rows);
            // The map's picture over the whole card, its own shape kept and cut
            // to fill it, a little above its middle (the owner's of 2026-12-08:
            // "the maps are stretched a bit too much": a picture over the top
            // part alone was a thin slice of it); the strip at its foot (the
            // map's name, its weather, the votes and their bar) and the mode's
            // tag at its top over it.
            var strip:int = compact ? 42 : 58;
            var stripTop:int = ch - strip;
            var tagTop:int = compact ? 7 : 10;
            var tagH:int = compact ? 21 : 24;
            for (var i:int = 0; i < room.cards.length; i++)
            {
                var card:Object = room.cards[i];
                var e:Object = win.entry(card.map);
                var cell:Sprite = new Sprite();
                cell.x = 16 + (i % CARD_COLUMNS) * (cw + CARD_GAP);
                cell.y = y + int(i / CARD_COLUMNS) * (ch + CARD_ROW_GAP);
                if (e != null)
                    cell.addChild(look.mapRender(e.level, e.weather, cw, ch, 2, CARD_PICTURE_TOP));
                var shade:Shape = new Shape();
                shade.graphics.beginFill(0x000000, 0.01);
                shade.graphics.drawRect(0, 0, cw, ch);
                shade.graphics.endFill();
                shade.graphics.beginFill(0x000000, 0.62);
                shade.graphics.drawRect(0, stripTop, cw, strip);
                shade.graphics.endFill();
                var share:Number = room.members.length > 0 ? card.votes / room.members.length : 0;
                var barY:int = ch - (compact ? 8 : 10);
                var barH:int = compact ? 4 : 5;
                shade.graphics.beginFill(0xFFFFFF, 0.14);
                shade.graphics.drawRect(12, barY, cw - 24, barH);
                shade.graphics.endFill();
                shade.graphics.beginFill(RoomsLook.GOLD, 1);
                shade.graphics.drawRect(12, barY, (cw - 24) * Math.min(1, share), barH);
                shade.graphics.endFill();
                var chosen:Boolean = room.phase == RoomPhase.COUNTDOWN && card.map == room.next;
                shade.graphics.lineStyle(card.mine || chosen ? 3 : 1, chosen ? 0xFFFFFF : card.mine ? RoomsLook.GOLD : 0x26323C);
                shade.graphics.drawRect(0, 0, cw, ch);
                cell.addChild(shade);
                // The vote is shut during the wait: its map marked, the rest dim.
                if (room.phase == RoomPhase.COUNTDOWN && !chosen)
                    cell.alpha = 0.45;
                // The chosen card's label on its own line under the mode tag
                // (beside it, a card a quarter of the window wide had no room
                // for either).
                if (chosen)
                    RoomsLook.fitSize(look.text(cell, win.say("st_srp_rooms_next_map").toUpperCase(), 12,
                        compact ? tagTop + tagH + 3 : NEXT_MAP_Y, cw - 24, compact ? 12 : 13, 0xFFFFFF), CARD_MODE_SMALLEST);
                var votes:TextField = compact
                    ? look.text(cell, String(card.votes), cw - 62, ch - 42, 52, 20, RoomsLook.GOLD, "right")
                    : look.text(cell, String(card.votes), cw - 70, ch - 52, 58, 24, RoomsLook.GOLD, "right");
                if (e != null)
                {
                    // The mode's tag as wide as its name (at most the card's
                    // width less its margins); the map's name up to the votes;
                    // each a smaller size where the card is too narrow for it,
                    // in the middle of its line.
                    var cardMode:int = card.mode != 0 ? card.mode : e.mode;
                    var mode:TextField = look.text(cell, win.modeName(cardMode).toUpperCase(), 16, tagTop + 3, cw - 44,
                        compact ? 12 : 13, 0xFFFFFF);
                    mode.y += RoomsLook.fitSize(mode, CARD_MODE_SMALLEST) / 2;
                    var tag:Shape = new Shape();
                    tag.graphics.lineStyle(1, RoomsLook.modeColour(cardMode));
                    tag.graphics.beginFill(0x000000, 0.7);
                    tag.graphics.drawRect(10, tagTop, Math.min(cw - 20, mode.textWidth + 16), tagH);
                    tag.graphics.endFill();
                    cell.addChildAt(tag, cell.getChildIndex(mode));
                    var mapName:TextField = look.text(cell, win.levelName(e.level), 12, ch - (compact ? 41 : 54),
                        cw - 12 - votes.textWidth - 22, compact ? 16 : 21, 0xFFFFFF);
                    mapName.y += RoomsLook.fitSize(mapName, compact ? CARD_MODE_SMALLEST : CARD_NAME_SMALLEST) / 2;
                    RoomsLook.fitSize(look.text(cell, win.weatherName(e.weather).toUpperCase(), 12, ch - (compact ? 23 : 30),
                        cw - 80, compact ? 11 : 13, 0xCDD8E0), compact ? 9 : CARD_MODE_SMALLEST);
                }
                cell.buttonMode = true;
                cell.mouseChildren = false;
                cell.name = String(i);
                cell.addEventListener(MouseEvent.CLICK, onVote, false, 0, true);
                look.route(cell, function(control:DisplayObject, e:MouseEvent):void
                {
                    RoomsLook.clickSound();
                    win.ask(RoomsWire.VOTE + Math.max(0, Math.min(RoomsWire.CARDS_MOST - 1, int(control.name))), 1);
                });
                look._content.addChild(cell);
            }
            y += rows * ch + (rows - 1) * CARD_ROW_GAP + 16;
            // The players: one list, the sides drawn when the match starts.
            var panel:Shape = new Shape();
            panel.graphics.lineStyle(1, 0x26323C);
            panel.graphics.beginFill(0x080C10, 0.78);
            panel.graphics.drawRect(16, y, look._w - 32, look._h - RoomsLook.FOOT_H - y - 8);
            panel.graphics.endFill();
            look._content.addChild(panel);
            look.text(look._content, win.say("st_srp_rooms_players").toUpperCase(), 28, y + 10, 140, 15, RoomsLook.LIGHT);
            // A private room: its owner's two teams (the owner's of
            // 2026-10-26); an open room: one list, the sides drawn at the start.
            var arranged:Boolean = RoomKind.isPrivate(room.kind) && room.teams != null;
            var roster:String = RoomsLook.occupied(room, room.members.length) + " / " + room.size * 2;
            if (arranged)
            {
                var hint:String = !room.owner ? "st_srp_rooms_teams_member"
                    : room.phase == RoomPhase.WAITING ? "st_srp_rooms_teams_owner" : "st_srp_rooms_teams_later";
                roster += "   ·   " + win.say(hint);
            }
            look.text(look._content, roster, 160, y + 11, look._w - 200, 14, RoomsLook.GREY);
            look.line(look._content, 17, y + 38, look._w - 34);
            // Every place at once (20 at most): the rows share the panel's
            // height, 34 at most, no scrolling.
            var inner:Sprite = new Sprite();
            inner.x = 28;
            inner.y = y + 40;
            look._content.addChild(inner);
            var slots:int = room.size * 2;
            var colW:Number;
            var rowH:int;
            var m:int;
            if (arranged)
            {
                // The open room's grid of 4 columns of 5, two a team: Team 1
                // left, Team 2 right, each filled down then across, its name
                // and count over it, a rule between the two.
                colW = (look._w - 32 - 24) / 4;
                var perTeam:int = int(slots / 2);
                var down:int = Math.ceil(perTeam / 2);
                rowH = Math.min(30, int((look._h - RoomsLook.FOOT_H - y - 8 - 46 - TEAM_HEAD) / down));
                var rule:Shape = new Shape();
                rule.graphics.beginFill(0x26323C, 1);
                rule.graphics.drawRect(2 * colW - 6, 0, 1, TEAM_HEAD + down * rowH);
                rule.graphics.endFill();
                inner.addChild(rule);
                var moving:Boolean = room.owner && room.phase == RoomPhase.WAITING;
                for (var t:int = 0; t < 2; t++)
                {
                    var k:int = 0;
                    for (m = 0; m < room.members.length; m++)
                    {
                        if (teamOf(m) != t)
                            continue;
                        // The owner's move: to the other team (the server
                        // refuses one onto a full team).
                        memberRow(inner, room, m, (2 * t + int(k / down)) * colW, TEAM_HEAD + (k % down) * rowH, colW, rowH,
                            moving ? (t == 0 ? "»" : "«") : null);
                        k++;
                    }
                    look.text(inner, win.say(t == 0 ? "st_srp_rooms_team_1" : "st_srp_rooms_team_2").toUpperCase() + "   " + k + " / " + perTeam,
                        2 * t * colW + 34, 0, 2 * colW - 50, 13, RoomsLook.GOLD);
                    // Its free places on one dim line after its last member.
                    if (k < perTeam)
                        look.text(inner, LocalizationData.format("st_srp_rooms_open_slots", perTeam - k),
                            (2 * t + int(k / down)) * colW + 34, TEAM_HEAD + (k % down) * rowH + int((rowH - 20) / 2),
                            colW - 50, 14, 0x4D5C67);
                }
            }
            else
            {
                colW = (look._w - 32 - 24) / 4;
                rowH = Math.min(34, int((look._h - RoomsLook.FOOT_H - y - 8 - 46) / Math.ceil(slots / 4)));
                for (m = 0; m < slots; m++)
                    memberRow(inner, room, m, (m % 4) * colW, int(m / 4) * rowH, colW, rowH, null);
            }
            // A room of a lower max level that takes us: one click there
            // (the server offers it only while we play no match).
            var buttons:Array = [[win.say("st_srp_rooms_leave"), onLeave, null]];
            // A private room waits for its owner's Start (no countdown).
            if (startsByOwner())
                buttons.push([win.say("st_srp_rooms_start_match"), onStart, null]);
            if (room.joinIn >= 0)
                buttons.push([win.say("st_srp_rooms_join_match"), onJoinMatch, null]);
            if (room.switchTo != null)
            {
                var to:Object = room.switchTo;
                buttons.push([win.say("st_srp_rooms_switch_to"), onSwitch, to]);
                // The game's own button, untinted (the owner's of 2026-10-21).
                var made:Array = look.footer(buttons);
                // Two buttons leave room for what the switch is; three do not.
                if (buttons.length < 3)
                {
                // What the switch is, left of the buttons: the room's gear cap,
                // whose it is and how full.
                var room_w:Number = made[0].x - 28;
                var fy:Number = look._h - RoomsLook.FOOT_H;
                look.text(look._content, LocalizationData.format("st_srp_rooms_switch_why", to.max), 16, fy + 5, room_w, 13, RoomsLook.GOLD);
                look.text(look._content, LocalizationData.format("st_srp_rooms_switch_who", to.name, to.players + " / " + to.size * 2),
                    16, fy + 24, room_w, 12, RoomsLook.GREY);
                }
            }
            else
                look.footer(buttons);
        }

        // A place of the room's list at (mx, my): the member at `m` of the
        // state (indices after the members are bots or free), its gear, red mark and name; for the
        // owner of a private room its kick and, with `move`, its move to the
        // other team.
        private function memberRow(inner:Sprite, room:Object, m:int, mx:Number, my:Number, colW:Number, rowH:int,
            move:String):void
        {
            var member:Object = m < room.members.length ? room.members[m] : null;
            var mid:int = int((rowH - 20) / 2);
            var under:Shape = new Shape();
            under.graphics.beginFill(0x1A232B, 1);
            under.graphics.drawRect(mx, my + rowH - 1, colW - 10, 1);
            under.graphics.endFill();
            inner.addChild(under);
            if (member == null)
            {
                if (m < RoomsLook.occupied(room, room.members.length))
                    look.botSlot(inner, mx + 34, my + mid, colW - 50, 16, room.phase == RoomPhase.IN_MATCH);
                else
                    look.text(inner, win.say("st_srp_rooms_open"), mx + 34, my + mid, colW - 50, 15, 0x4D5C67);
                return;
            }
            // A right-click on it: its equipment, by its place and the
            // state's serial, as a kick names it (`onContentClick`).
            var hitArea:Shape = new Shape();
            hitArea.graphics.beginFill(0x000000, 0.01);
            hitArea.graphics.drawRect(mx, my, colW - 10, rowH);
            hitArea.graphics.endFill();
            inner.addChild(hitArea);
            _roomHits.push({"control": hitArea, "name": member.name, "place": m,
                "how": LobbyMenu.PLAYER_INFO_BY_ROOM_PLACE,
                "player": m + RoomsWire.MEMBERS_MAX * (int(room.serial) % RoomsWire.KICK_CHECKS)});
            look.text(inner, String(member.gear), mx, my + mid + 1, 26, 14, member.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.DIM, "right");
            // A red mark: this kit cannot play the next match as it is
            // now; the match starts without it and takes it out of the room.
            var nameX:Number = mx + 34;
            if (member.fit != RoomFit.YES)
            {
                var mark:Shape = new Shape();
                mark.graphics.beginFill(RoomsLook.RED, 1);
                mark.graphics.drawCircle(mx + 40, my + mid + 10, 7);
                mark.graphics.endFill();
                inner.addChild(mark);
                look.text(inner, "!", mx + 33, my + mid + 1, 14, 12, 0xFFFFFF, "center");
                nameX = mx + 52;
            }
            // The buttons at the row's right end: the move, then the kick.
            var buttons:int = (move != null ? 1 : 0) + (room.owner && RoomKind.isPrivate(room.kind) && !member.me ? 1 : 0);
            // A long name cut to its place, the owner's tag kept whole.
            // Away (its game gone for now): grey until it is back, or out
            // of the room after about 90 s (`memberColour`).
            // A squad's icon after the name: the name gives it its room.
            var iconW:Number = member.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var nameField:TextField = look.text(inner, "", nameX, my + mid,
                colW - 46 - 34 * Math.max(1, buttons) - (nameX - mx - 34) - iconW, 16, RoomsLook.memberColour(member));
            // The creator is named only in a private room: a public room (made from Play) has no owner
            // (the owner, 2026-11-15: "we should also remove from public lobbies ... the (owner) tag",
            // "since there are no room owners right now").
            RoomsLook.fitName(nameField, member.name, member.owner && RoomKind.isPrivate(room.kind) ? "  (" + win.say("st_srp_rooms_owner_tag") + ")" : "");
            look.squadIcon(inner, nameField, member.squad, member.squad == RoomsLook.ourSquad(room.members), 16);
            var bx:Number = mx + colW - 44;
            // A private room's teams: small buttons inside the row (its rows
            // are lower than the game's button).
            if (RoomKind.isPrivate(room.kind) && room.teams != null)
            {
                var ch:int = Math.min(22, rowH - 4);
                var cy:Number = my + int((rowH - ch) / 2);
                // Each in its own column: the kick last, the move left of it
                // (the owner's own row has no kick).
                bx = mx + colW - 10 - CHIP_W;
                if (room.owner && !member.me)
                    chip(inner, "×", bx, cy, ch, onKickAt, m);
                if (move != null)
                    chip(inner, move, bx - CHIP_W - 4, cy, ch, onMoveAt, m);
                return;
            }
            var by:Number = my + int((rowH - 28) / 2);
            // Only a private room (a PIN) turns a member out.
            if (room.owner && RoomKind.isPrivate(room.kind) && !member.me)
                look.button(inner, "×", bx, by, 30, onKick, m, 28);
        }

        // A small button of a row: a framed box with its label, the row's
        // look; `act(m)` on a click (Scaleform's press too, RoomsLook.route).
        private function chip(inner:Sprite, label:String, x:Number, y:Number, h:int, act:Function, m:int):void
        {
            var box:Sprite = new Sprite();
            box.x = x;
            box.y = y;
            box.graphics.lineStyle(1, 0x3A4854);
            box.graphics.beginFill(0x0F151A, 1);
            box.graphics.drawRect(0, 0, CHIP_W, h);
            box.graphics.endFill();
            look.text(box, label, 0, int((h - 21) / 2), CHIP_W, 14, RoomsLook.GOLD, "center");
            box.buttonMode = true;
            box.mouseChildren = false;
            box.name = label + m;
            box.addEventListener(MouseEvent.CLICK, function(e:MouseEvent):void
            {
                RoomsLook.clickSound();
                act(m);
            });
            look.route(box, function(control:DisplayObject, e:MouseEvent):void
            {
                RoomsLook.clickSound();
                act(m);
            });
            inner.addChild(box);
        }

        private function onKickAt(m:int):void
        {
            if (win._room != null)
                win.ask(RoomsWire.KICK + m + RoomsWire.MEMBERS_MAX * (int(win._room.serial) % RoomsWire.KICK_CHECKS), 1);
        }

        // The owner moves the member at that place to the other team: the
        // place and the state's serial, as a kick names it.
        private function onMoveAt(m:int):void
        {
            if (win._room != null)
                win.ask(RoomsWire.MOVE + m + RoomsWire.MEMBERS_MAX * (int(win._room.serial) % RoomsWire.KICK_CHECKS), 1);
        }

        // The team of the member at `m` of a private room's list (`A;<sides>`).
        internal function teamOf(m:int):int
        {
            var teams:String = win._room != null && win._room.teams != null ? win._room.teams : "";
            return teams.charAt(m) == "1" ? 1 : 0;
        }

        // Whether the asker may start its room's match now: it owns a private
        // room (a PIN) that is not playing one (the server checks it too).
        internal function startsByOwner():Boolean
        {
            var room:Object = win._room;
            return room != null && RoomKind.isPrivate(room.kind) && room.owner && room.phase == RoomPhase.WAITING;
        }

        private function myFit():int
        {
            if (win._room != null)
                for (var i:int = 0; i < win._room.members.length; i++)
                    if (win._room.members[i].me)
                        return win._room.members[i].fit;
            return RoomFit.YES;
        }

        internal function alertNear():void
        {
            if (win._room == null || win._room.phase != RoomPhase.VOTE || _alerted)
                return;
            var left:int = win._room.secs - int((getTimer() - win._roomAt) / 1000);
            if (left <= ALERT_SECS)
            {
                _alerted = true;
                RoomsLook.gameSound(UiSound.INVITE);
            }
        }

        // The countdown, kept moving between the server's answers.
        internal function banner():void
        {
            if (win._room == null || _banner == null || _banner.parent != look._content)
                return;
            var passed:int = int((getTimer() - win._roomAt) / 1000);
            var fit:int = myFit();
            var unfit:String = fit == RoomFit.KIT ? win.say("st_srp_rooms_unfit_kit") : fit == RoomFit.GEAR ? win.say("st_srp_rooms_unfit_gear") : "";
            if (win._room.phase == RoomPhase.VOTE)
            {
                _bannerLabel.text = win.say("st_srp_rooms_voting").toUpperCase();
                _banner.text = RoomsText.clock(win._room.secs - passed);
                // No vote hint (the owner's of 2026-10-30): only its kit or gear.
                _bannerHint.text = unfit;
            }
            else if (win._room.phase == RoomPhase.COUNTDOWN)
            {
                _bannerLabel.text = win.say("st_srp_rooms_starts").toUpperCase();
                _banner.text = RoomsText.clock(win._room.secs - passed);
                var e:Object = win.entry(win._room.next);
                _bannerHint.text = unfit != "" ? unfit : (e != null ? win.say("st_srp_rooms_next_map") + ": " + win.levelName(e.level) + " · "
                    + win.weatherName(e.weather) + " · " + win.modeName(e.mode) : "");
            }
            else if (win._room.phase == RoomPhase.IN_MATCH)
            {
                _bannerLabel.text = win.say("st_srp_rooms_playing").toUpperCase();
                // The map its match is played on (the server's `L` row) and its mode.
                var played:Object = win.entry(win._room.last);
                var playedMode:int = win._room.lastMode != 0 ? win._room.lastMode : (played != null ? played.mode : 0);
                RoomsLook.fitName(_bannerMap, played != null ? win.levelName(played.level) + " · " + win.modeName(playedMode) : "", "");
                _banner.text = RoomsText.clock(win._room.secs + passed);
                // Waiting to go into it: the seconds left, counted here; or
                // why it cannot go in now; or its own kit or gear.
                var why:String = RoomsText.joinWhyText(win._room.joinWhy);
                _bannerHint.text = win._room.joinIn >= 0
                    ? LocalizationData.format("st_srp_rooms_join_in", Math.max(0, win._room.joinIn - passed))
                    : why != "" ? why
                    : unfit != "" ? unfit : win.say("st_srp_rooms_late_hint");
            }
            else if (RoomKind.isPrivate(win._room.kind))
            {
                // A private room: its owner's Start, nobody's count.
                _bannerLabel.text = win.say("st_srp_rooms_waiting_short").toUpperCase();
                _banner.text = win._room.members.length + " / " + win._room.size * 2;
                _bannerHint.text = unfit != "" ? unfit : win._room.owner ? win.say("st_srp_rooms_start_hint") : win.say("st_srp_rooms_waiting_owner");
            }
            else
            {
                _bannerLabel.text = win.say("st_srp_rooms_waiting_short").toUpperCase();
                _banner.text = win._room.members.length + " / " + win._room.min;
                _bannerHint.text = win.say("st_srp_rooms_waiting");
            }
        }

        // LEAVE in the room: the only way out of it (the cross only hides
        // the window).
        private function onLeave(e:Event):void
        {
            if (win._view == "room" && win._room != null)
                win.ask(RoomsWire.LEAVE, 1);
        }

        // Into the room's match now, without waiting for the countdown.
        private function onJoinMatch(e:Event):void
        {
            if (win._steps.length > 0)
                return;
            win.busy(e);
            win.ask(RoomsWire.JOIN_MATCH, 1);
            win._fastUntil = getTimer() + 5000;
        }

        // A private room's owner starts its match now, with whoever is in.
        private function onStart(e:Event):void
        {
            if (win._steps.length > 0 || !startsByOwner())
                return;
            win.busy(e);
            win.ask(RoomsWire.START, 1);
            win._fastUntil = getTimer() + 5000;
        }

        // The room offered of a lower max level: joining it leaves ours.
        private function onSwitch(e:Event):void
        {
            var to:Object = e.currentTarget.data;
            if (to == null || win._steps.length > 0)
                return;
            win.busy(e);
            win._code = RoomCode.NONE;
            win.ask(RoomsWire.JOIN + to.key, 1);
            win._fastUntil = getTimer() + 5000;
        }

        private function onVote(e:Event):void
        {
            RoomsLook.clickSound();
            win.ask(RoomsWire.VOTE + Math.max(0, Math.min(RoomsWire.CARDS_MOST - 1, int(e.currentTarget.name))), 1);
        }

        private function onKick(e:Event):void
        {
            // The place in the list this state gave, and that state's serial:
            // a kick from an older list does nothing.
            if (win._room != null)
                win.ask(RoomsWire.KICK + int(e.currentTarget.data) + RoomsWire.MEMBERS_MAX * (int(win._room.serial) % RoomsWire.KICK_CHECKS), 1);
        }

        // The whole name of the member at that place of our room (the state
        // cuts a long one at 32 bytes and ends it with "…"): from our room's
        // member rows (`S1;G`) when they have it, else the state's.
        internal function wholeName(place:int, cut:String):String
        {
            if (win._room == null || win._seen == null || win._seen.key != win._room.key || place >= win._seen.members.length)
                return cut;
            var whole:String = String(win._seen.members[place].name);
            var head:String = cut.charAt(cut.length - 1) == RoomsLook.DOTS ? cut.substr(0, cut.length - 1) : cut;
            return whole.substr(0, head.length) == head ? whole : cut;
        }
    }
}
