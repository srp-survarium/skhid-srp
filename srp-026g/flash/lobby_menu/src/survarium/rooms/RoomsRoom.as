package survarium.rooms
{
   import survarium.Util;
    import flash.display.GradientType;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.filters.GlowFilter;
    import flash.geom.Matrix;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.constants.RoomCode;
    import survarium.constants.RoomFit;
    import survarium.constants.GameMode;
    import survarium.constants.RoomKind;
    import survarium.constants.RoomPhase;
    import survarium.constants.UiSound;
    import survarium.data.LocalizationData;
    import top_fla.topFactionIcons_80;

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
        // since the fourth; the longest name, in either layout: "Stacja Radarowa "Vostok" (v0.11-skhid)").
        private static const CARD_GAP:int = 14;
        private static const CARD_NAME_SMALLEST:int = 12;
        private static const CARD_MODE_SMALLEST:int = 10;
        // The cards a row holds, and the gap between two rows of them.
        private static const CARD_COLUMNS:int = 4;
        private static const CARD_ROW_GAP:int = 10;
        // Where a card cuts its map's picture, of the picture's height: a
        // little above its middle, so the skyline stays.
        private static const CARD_PICTURE_TOP:Number = 0.4;
        // The mode's tag and the votes' badge of a card.
        private static const TAG_H:int = 24;
        // The middles of a card's lines from its foot: the map's name and the weather under it; and of
        // the chosen card's "NEXT MAP", from the card's top, under the mode's tag.
        private static const MAP_LINE:Number = 39;
        private static const WEATHER_LINE:Number = 20;
        private static const NEXT_LINE:Number = 50;
        // The same in a grid of two rows, its cards lower: "NEXT MAP" beside the emblems.
        private static const GRID_MAP_LINE:Number = 35;
        private static const GRID_WEATHER_LINE:Number = 18;
        private static const GRID_NEXT_LINE:Number = 44;
        private static const GRID_EMBLEM_H:int = 22;
        // The middle of the line that says what the room is, over the banner; the banner, and in it
        // the hint and the map played on, one over the other.
        private static const INFO_LINE:Number = 62;
        private static const BANNER_Y:Number = 76;
        private static const BANNER_H:Number = 50;
        private static const HINT_LINE:Number = -9;
        private static const PLAYED_LINE:Number = 10;
        // The head over the players.
        private static const PLAYERS_H:Number = 38;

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
            // of 2026-10-26). A match with bots where each plays alone (the
            // state's `Z` row) says its players in all instead of two sides.
            var own:int = int(room.ownPlayers);
            var count:String = own > 0 ? LocalizationData.format("st_srp_pvb_players", own)
                : RoomKind.isPrivate(room.kind) ? "" : RoomsText.teamSize(room.size);
            // A mission's room says only its marks: its mission is below the banner.
            var mission:Boolean = RoomKind.hasMission(room.kind);
            var info:String = mission ? RoomKind.marks(room.kind).join("  ·  ")
                : win.say("st_srp_rooms_level") + " " + String(Util.equipmentLevel(room.level))
                    + (RoomKind.isPrivate(room.kind) ? "" : "  ·  " + win.say("st_srp_rooms_max") + " " + win.levelText(room.max))
                    + (count != "" ? "  ·  " + count : "")
                    + [""].concat(RoomKind.marks(room.kind)).join("  ·  ");
            look.rowText(look._content, info, 16, INFO_LINE, look._w - 32, 15, RoomsLook.GREY);
            // The banner: the phase and its time.
            var band:Shape = new Shape();
            band.graphics.beginFill(room.phase == RoomPhase.WAITING ? 0x0A0E12 : 0x3C280C, 0.85);
            band.graphics.drawRect(1, BANNER_Y, look._w - 2, BANNER_H);
            band.graphics.endFill();
            look._content.addChild(band);
            var middle:Number = BANNER_Y + BANNER_H / 2;
            _bannerLabel = look.rowText(look._content, "", 16, middle, 300, 15, RoomsLook.GREY);
            _banner = look.rowText(look._content, "", 260, middle, 200, 30, room.phase == RoomPhase.WAITING ? RoomsLook.LIGHT : RoomsLook.GOLD);
            // In its match: the hint higher, the match's map and mode under it.
            var playing:Boolean = room.phase == RoomPhase.IN_MATCH;
            _bannerHint = look.rowText(look._content, "", 440, playing ? middle + HINT_LINE : middle, look._w - 456, 15, RoomsLook.GREY);
            _bannerMap = look.rowText(look._content, "", 440, middle + PLAYED_LINE, look._w - 456, 13, RoomsLook.LIGHT);
            banner();
            if (mission)
            {
                win.missionView.render(room, BANNER_Y + BANNER_H);
                footer(room);
                return;
            }
            var y:Number = ballot(room);
            // The players: one list, the sides drawn when the match starts.
            var panel:Shape = new Shape();
            panel.graphics.lineStyle(1, 0x26323C);
            panel.graphics.beginFill(0x080C10, 0.78);
            panel.graphics.drawRect(16, y, look._w - 32, look._h - RoomsLook.FOOT_H - y - 8);
            panel.graphics.endFill();
            look._content.addChild(panel);
            var players:TextField = look.rowText(look._content, win.say("st_srp_rooms_players").toUpperCase(), 28, y + PLAYERS_H / 2, 140, 15, RoomsLook.LIGHT);
            // A private room: its owner's two teams (the owner's of
            // 2026-10-26); an open room, or a match where each plays alone:
            // one list, the sides drawn at the start.
            var arranged:Boolean = RoomKind.isPrivate(room.kind) && room.teams != null && own <= 0;
            var roster:String = RoomsLook.fill(room, room.members.length);
            if (arranged)
            {
                var hint:String = !room.owner ? "st_srp_rooms_teams_member"
                    : room.phase == RoomPhase.WAITING ? "st_srp_rooms_teams_owner" : "st_srp_rooms_teams_later";
                roster += "   ·   " + win.say(hint);
            }
            look.textBeside(players, roster, 160, look._w - 200, 14, RoomsLook.GREY);
            look.line(look._content, 17, y + PLAYERS_H, look._w - 34);
            // Every place at once (20 at most): the rows share the panel's
            // height, 34 at most, no scrolling.
            var inner:Sprite = new Sprite();
            inner.x = 28;
            inner.y = y + PLAYERS_H + 2;
            look._content.addChild(inner);
            var slots:int = Math.max(RoomsLook.places(room), room.members.length);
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
                        look.rowText(inner, LocalizationData.format("st_srp_rooms_open_slots", perTeam - k),
                            (2 * t + int(k / down)) * colW + 34, TEAM_HEAD + (k % down) * rowH + int(rowH / 2),
                            colW - 50, 16, 0x4D5C67);
                }
            }
            else
            {
                colW = (look._w - 32 - 24) / 4;
                rowH = Math.min(34, int((look._h - RoomsLook.FOOT_H - y - 8 - 46) / Math.ceil(slots / 4)));
                for (m = 0; m < slots; m++)
                    memberRow(inner, room, m, (m % 4) * colW, int(m / 4) * rowH, colW, rowH, null);
            }
            footer(room);
        }

        private function footer(room:Object):void
        {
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
                look.text(look._content, LocalizationData.format("st_srp_rooms_switch_why", Util.equipmentLevel(to.max)), 16, fy + 5, room_w, 13, RoomsLook.GOLD);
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
        internal function memberRow(inner:Sprite, room:Object, m:int, mx:Number, my:Number, colW:Number, rowH:int,
            move:String):void
        {
            // A mission's room lists its players from the list's edge, with no gear level and no
            // team's numbers.
            var mission:Boolean = RoomKind.hasMission(room.kind);
            var indent:Number = mission ? 0 : 34;
            var member:Object = m < room.members.length ? room.members[m] : null;
            var middle:Number = my + int(rowH / 2);
            var under:Shape = new Shape();
            under.graphics.beginFill(0x1A232B, 1);
            under.graphics.drawRect(mx, my + rowH - 1, colW - 10, 1);
            under.graphics.endFill();
            inner.addChild(under);
            if (member == null)
            {
                if (m < RoomsLook.occupied(room, room.members.length))
                    look.botSlot(inner, mx + indent, middle, colW - 50, 16, room.phase == RoomPhase.IN_MATCH);
                else
                    look.rowText(inner, win.say(mission ? "st_srp_rooms_free_place" : "st_srp_rooms_open"), mx + indent, middle,
                        colW - 50, 16, mission ? RoomsLook.GREY : 0x4D5C67);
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
            // A red mark: this kit cannot play the next match as it is
            // now; the match starts without it and takes it out of the room.
            var nameX:Number = mx + indent;
            if (member.fit != RoomFit.YES)
            {
                look.unfitMark(inner, nameX + 6, middle, 7, 12);
                nameX += 18;
            }
            // The buttons at the row's right end: the move, then the kick.
            var buttons:int = (move != null ? 1 : 0) + (room.owner && RoomKind.isPrivate(room.kind) && !member.me ? 1 : 0);
            // A long name cut to its place, the owner's tag kept whole.
            // Away (its game gone for now): grey until it is back, or out
            // of the room after about 90 s (`memberColour`).
            // A squad's icon after the name: the name gives it its room.
            var iconW:Number = member.squad > 0 ? RoomsLook.SQUAD_ICON_W + 8 : 0;
            var nameField:TextField = look.rowText(inner, "", nameX, middle,
                colW - 46 + (34 - indent) - 34 * Math.max(1, buttons) - (nameX - mx - indent) - iconW, 16, RoomsLook.memberColour(member));
            // The creator is named only in a private room: a public room (made from Play) has no owner
            // (the owner, 2026-11-15: "we should also remove from public lobbies ... the (owner) tag",
            // "since there are no room owners right now").
            var tag:String = member.owner && RoomKind.isPrivate(room.kind) ? "(" + win.say("st_srp_rooms_owner_tag") + ")" : "";
            RoomsLook.fitName(nameField, member.name, tag != "" && !mission ? "  " + tag : "");
            // A mission's room says it small and dim after the name.
            if (mission && tag != "")
                look.textBeside(nameField, tag, nameX + nameField.textWidth + iconW + 14, 100, 12, RoomsLook.GREY);
            if (!mission)
                look.textBeside(nameField, String(Util.equipmentLevel(member.gear)), mx, 26, 14, member.fit == RoomFit.GEAR ? RoomsLook.RED : RoomsLook.DIM, "right");
            look.squadIcon(inner, nameField, member.squad, member.squad == RoomsLook.ourSquad(room.members), 16);
            var bx:Number = mx + colW - 44;
            // A private room's teams: small buttons inside the row (its rows
            // are lower than the game's button).
            if (RoomKind.isPrivate(room.kind) && (room.teams != null || mission))
            {
                var ch:int = 2 * int(Math.min(22, rowH - 4) / 2);
                var cy:Number = middle - ch / 2;
                // Each in its own column: the kick last, the move left of it
                // (the owner's own row has no kick).
                bx = mx + colW - 10 - CHIP_W;
                if (room.owner && !member.me)
                    chip(inner, "×", bx, cy, ch, onKickAt, m);
                if (move != null)
                    chip(inner, move, bx - CHIP_W - 4, cy, ch, onMoveAt, m);
                return;
            }
            // Only a private room (a PIN) turns a member out.
            if (room.owner && RoomKind.isPrivate(room.kind) && !member.me)
                look.button(inner, "×", bx, middle - 14, 30, onKick, m, 28);
        }

        // A small button of a row: a framed box with its label, the row's
        // look; `act(m)` on a press.
        private function chip(inner:Sprite, label:String, x:Number, y:Number, h:int, act:Function, m:int):void
        {
            var box:Sprite = new Sprite();
            box.x = x;
            box.y = y;
            box.graphics.lineStyle(1, 0x3A4854);
            box.graphics.beginFill(0x0F151A, 1);
            box.graphics.drawRect(0, 0, CHIP_W, h);
            box.graphics.endFill();
            look.rowText(box, label, 0, h / 2, CHIP_W, 14, RoomsLook.GOLD, "center");
            box.name = label + m;
            look.presses.add(box, function(at:Sprite):void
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
                hint(unfit, "");
            }
            else if (win._room.phase == RoomPhase.COUNTDOWN)
            {
                _bannerLabel.text = win.say("st_srp_rooms_starts").toUpperCase();
                _banner.text = RoomsText.clock(win._room.secs - passed);
                var e:Object = win.entry(win._room.next);
                hint(unfit, e != null ? win.say("st_srp_rooms_next_map") + ": " + win.levelName(e.level) + " · "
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
                _banner.text = win._room.members.length + " / " + RoomsLook.places(win._room);
                hint(unfit, win.say(win._room.owner ? "st_srp_rooms_start_hint" : "st_srp_rooms_waiting_owner"));
            }
            else
            {
                _bannerLabel.text = win.say("st_srp_rooms_waiting_short").toUpperCase();
                _banner.text = win._room.members.length + " / " + (win._room.mixed ? RoomsLook.places(win._room) : win._room.min);
                hint("", win.say(win._room.mixed ? "st_srp_rooms_vote_bots" : "st_srp_rooms_waiting"));
                RoomsLook.fitSize(_bannerHint, 11);
                Letters.onFoot(_bannerHint, Letters.footOf(_bannerLabel));
            }
        }

        // The banner's line while no match is played: what is wrong with our own kit or gear, else why
        // the room's match did not start, else what the phase has to say.
        private function hint(unfit:String, usual:String):void
        {
            var refused:String = unfit == "" ? win.refusal() : "";
            _bannerHint.text = unfit != "" ? unfit : refused != "" ? refused : usual;
            _bannerHint.textColor = refused != "" ? RoomsLook.REFUSED : RoomsLook.GREY;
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
            win._code = RoomCode.NONE;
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

        // A second row uses the space below the countdown. Keep the roster
        // at the same height as a single-row vote, even with all 16 seats full.
        private function ballot(room:Object):int
        {
            var count:int = room.cards.length;
            var grid:Boolean = room.mixed ? room.botCards > 0 : count > CARD_COLUMNS;
            var title:String = win.say("st_srp_rooms_vote").toUpperCase();
            if (grid)
                look.rowText(look._content, title, look._w - 416, INFO_LINE, 400, 15, RoomsLook.LIGHT, "right");
            else
                look.text(look._content, title, 16, 140, 400, 16, RoomsLook.LIGHT);
            var top:int = grid ? 138 : 168;
            var width:int = int((look._w - 32 - (CARD_COLUMNS - 1) * CARD_GAP) / CARD_COLUMNS);
            var area:int = Math.min(190, int((look._h - 168) * 0.48));
            if (RoomKind.isPrivate(room.kind) && room.teams != null)
                area -= TEAM_HEAD;
            var bottom:int = 168 + area;
            var height:int = grid ? int((bottom - top - CARD_ROW_GAP) / 2) : area;
            for (var i:int = 0; i < count; i++)
            {
                // The server sends the bot cards first; PvP is the first row (the owner, 2026-12-14:
                // "pvp is more dominant"), the bots' its own second even with fewer than four PvP
                // maps. The click still sends the actual card index.
                var slot:int = !room.mixed ? i : i < room.botCards ? CARD_COLUMNS + i : i - room.botCards;
                var cell:Sprite = voteCard(room, room.cards[i], width, height, grid, i);
                cell.x = 16 + (slot % CARD_COLUMNS) * (width + CARD_GAP);
                cell.y = top + int(slot / CARD_COLUMNS) * (height + CARD_ROW_GAP);
                cell.name = String(i);
                look.presses.add(cell, onVote);
                look._content.addChild(cell);
            }
            return bottom + 16;
        }

        private function voteCard(room:Object, card:Object, w:int, h:int, grid:Boolean, index:int):Sprite
        {
            var cell:Sprite = new Sprite();
            var entry:Object = win.entry(card.map);
            if (entry != null)
                cell.addChild(look.mapRender(entry.level, entry.weather, w, h, 2, CARD_PICTURE_TOP));
            var chosen:Boolean = room.phase == RoomPhase.COUNTDOWN && card.map == room.next;
            if (room.phase == RoomPhase.COUNTDOWN && !chosen)
                cell.alpha = 0.45;

            var shade:Shape = new Shape();
            cell.addChild(shade);
            if (grid)
            {
                // A clear middle band for the landscape, fading into the map name.
                var fade:Matrix = new Matrix();
                fade.createGradientBox(w, h, Math.PI / 2);
                shade.graphics.beginGradientFill(GradientType.LINEAR, [0x04090D, 0x04090D, 0x04090D, 0x04090D],
                    [0.68, 0.04, 0.78, 0.97], [0, 88, 186, 255], fade);
                shade.graphics.drawRect(0, 0, w, h);
                shade.graphics.endFill();
            }
            else
            {
                shade.graphics.beginFill(0x000000, 0.62);
                shade.graphics.drawRect(0, h - 58, w, 58);
                shade.graphics.endFill();
            }
            var share:Number = room.members.length > 0 ? card.votes / room.members.length : 0;
            // The progress bar sits inside the selection frame on all four sides.
            var barY:int = h - (grid ? 8 : 10);
            var barH:int = grid ? 3 : 5;
            shade.graphics.beginFill(0xFFFFFF, 0.14);
            shade.graphics.drawRect(12, barY, w - 24, barH);
            shade.graphics.endFill();
            shade.graphics.beginFill(RoomsLook.GOLD);
            shade.graphics.drawRect(12, barY, (w - 24) * share, barH);
            shade.graphics.endFill();
            shade.graphics.lineStyle(card.mine || chosen ? 3 : 1, chosen ? 0xFFFFFF : card.mine ? RoomsLook.GOLD : 0x26323C);
            shade.graphics.drawRect(0, 0, w, h);

            var tagTop:int = grid ? 7 : 10;
            var votes:TextField = null;
            var nameWidth:int = w - 24;
            var modeWidth:int = w - 44;
            var mode:int = card.mode != 0 || !entry ? card.mode : entry.mode;
            if (grid)
            {
                // Give the full translated Faction Wars name a line of its own.
                // The count and check mark fit alongside "Next" on the right.
                var fullLine:Boolean = mode == GameMode.FACTION_WARS;
                var left:int = voteBadge(cell, card, w, fullLine ? GRID_NEXT_LINE - TAG_H / 2 : tagTop);
                modeWidth = fullLine ? w - 32 : left - 26;
            }
            else
            {
                votes = look.rowText(cell, String(card.votes), w - 70, h - MAP_LINE, 58, 24, RoomsLook.GOLD, "right");
                nameWidth = w - votes.textWidth - 34;
            }
            var nextWidth:int = w - 24;
            if (card.factions != null)
            {
                var emblemLeft:int = voteEmblems(cell, card.factions, w, h, grid);
                if (grid)
                    nextWidth = emblemLeft - 16;
            }
            if (chosen)
                look.rowText(cell, win.say("st_srp_rooms_next_map").toUpperCase(), 12,
                    grid ? GRID_NEXT_LINE : NEXT_LINE, nextWidth, 13, 0xFFFFFF, "left", CARD_MODE_SMALLEST);
            var weatherLine:Number = h - (grid ? GRID_WEATHER_LINE : WEATHER_LINE);
            var weatherSize:int = grid ? 12 : 13;
            if (room.mixed)
            {
                // The row's kind as plain text on the weather's line (the owner, 2026-12-13: filled
                // plates were "too heavy for this ui").
                var bots:Boolean = index < room.botCards;
                look.rowText(cell, bots ? win.say("st_srp_rooms_bots").toUpperCase() : "PvP",
                    w - 106, weatherLine, 94, weatherSize, bots ? RoomsLook.GOLD : 0xCDD8E0, "right", CARD_MODE_SMALLEST);
            }
            if (entry == null)
                return cell;

            var title:String = win.modeName(mode);
            var label:TextField = look.rowText(cell, title.toUpperCase(), 16, tagTop + TAG_H / 2,
                modeWidth, 13, 0xFFFFFF, "left", CARD_MODE_SMALLEST);
            var tag:Shape = new Shape();
            if (grid)
            {
                tag.graphics.beginFill(0x050A0E, 0.8);
                tag.graphics.drawRect(8, tagTop, label.textWidth + 18, TAG_H);
                tag.graphics.endFill();
                tag.graphics.beginFill(RoomsLook.modeColour(mode));
                tag.graphics.drawRect(8, tagTop, 3, TAG_H);
            }
            else
            {
                tag.graphics.lineStyle(1, RoomsLook.modeColour(mode));
                tag.graphics.beginFill(0x000000, 0.7);
                tag.graphics.drawRect(10, tagTop, Math.min(w - 20, label.textWidth + 16), TAG_H);
            }
            tag.graphics.endFill();
            cell.addChildAt(tag, cell.getChildIndex(label));
            var mapName:TextField = look.rowText(cell, win.levelName(entry.level), 12, h - (grid ? GRID_MAP_LINE : MAP_LINE),
                nameWidth, grid ? 19 : 21, 0xFFFFFF, "left", CARD_NAME_SMALLEST);
            if (votes != null)
                Letters.onFoot(votes, Letters.footOf(mapName));
            look.rowText(cell, win.weatherName(entry.weather).toUpperCase(), 12, weatherLine,
                w - (room.mixed ? 122 : 80), weatherSize, 0xCDD8E0, "left", CARD_MODE_SMALLEST);
            return cell;
        }

        // The lobby's original faction strip has a neutral first frame, then
        // Scavengers, Black Market, Renaissance and Border in faction ID order.
        // Keep both emblems between the mode and map names, clear of the votes.
        private static function voteEmblems(cell:Sprite, factions:Array, w:int, h:int, grid:Boolean):int
        {
            var size:int = grid ? GRID_EMBLEM_H : 38;
            var left:int = int(w / 2) - size - 3;
            for (var team:int = 0; team < 2; team++)
            {
                var icon:topFactionIcons_80 = new topFactionIcons_80();
                icon.gotoAndStop(factions[team] + 1);
                icon.scaleX = icon.scaleY = size / Math.max(icon.width, icon.height);
                icon.x = left + team * (size + 6);
                icon.y = grid ? GRID_NEXT_LINE - GRID_EMBLEM_H / 2 : int((h - size) / 2) - 10;
                icon.filters = [new GlowFilter(0x000000, 0.9, 3, 3, 2)];
                cell.addChild(icon);
            }
            return left;
        }

        // The badge's left edge is the space available for the mode tag.
        private function voteBadge(cell:Sprite, card:Object, w:int, top:int):int
        {
            const numberWidth:int = 29;
            var badge:int = numberWidth + (card.mine ? 20 : 0);
            var left:int = w - badge - 7;
            var plate:Shape = new Shape();
            plate.graphics.beginFill(card.mine ? RoomsLook.GOLD : 0x050A0E, card.mine ? 1 : 0.84);
            plate.graphics.drawRect(left, top, badge, TAG_H);
            plate.graphics.endFill();
            if (card.mine)
            {
                plate.graphics.lineStyle(2.5, 0x101418);
                plate.graphics.moveTo(left + 7, top + 12);
                plate.graphics.lineTo(left + 11, top + 16);
                plate.graphics.lineTo(left + 18, top + 8);
            }
            cell.addChild(plate);
            look.rowText(cell, String(card.votes), w - 7 - numberWidth, top + TAG_H / 2, numberWidth, 17,
                card.mine ? 0x101418 : RoomsLook.LIGHT, "center");
            return left;
        }

        private function onVote(card:Sprite):void
        {
            RoomsLook.clickSound();
            win.ask(RoomsWire.VOTE + int(card.name), 1);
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
