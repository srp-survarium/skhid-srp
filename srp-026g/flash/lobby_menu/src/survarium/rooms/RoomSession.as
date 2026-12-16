package survarium.rooms
{
    import flash.display.DisplayObject;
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
    public class RoomSession
    {
        // The vote's alert: the game's (UiSound.INVITE, its important
        // message's), not the match's own start (UiSound.MATCH_FOUND), the owner's; once a vote, when 10 s
        // or less are left of it (the vote runs until the match starts, the
        // owner's of 2026-10-19), also with the window hidden.
        private static const ALERT_SECS:int = 10;
        protected var win:RoomsWindow;
        protected var look:RoomsSkin;
        protected var _banner:TextField;
        protected var _bannerLabel:TextField;
        protected var _bannerHint:TextField;
        // In its match: the map and mode it is played on, under the hint.
        protected var _bannerMap:TextField;
        internal var _alerted:Boolean = false;
        // A right-click on a member: the game's right-click menu with "Show
        // player's information" (LobbyMenu.showPlayerInfoMenu, the
        // player-gear feature), naming the member by its place in our room's
        // state and its serial (as a kick does).
        internal var _roomHits:Array = [];

        public function RoomSession(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        protected function onKickAt(m:int):void
        {
            if (win._room != null)
                win.ask(RoomsWire.KICK + m + RoomsWire.MEMBERS_MAX * (int(win._room.serial) % RoomsWire.KICK_CHECKS), 1);
        }

        // The owner moves the member at that place to the other team: the
        // place and the state's serial, as a kick names it.
        protected function onMoveAt(m:int):void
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
                _banner.text = win._room.members.length + " / " + (win._room.mixed ? win._room.size * 2 : win._room.min);
                _bannerHint.text = win.say(win._room.mixed ? "st_srp_rooms_vote_bots" : "st_srp_rooms_waiting");
                if (!_bannerHint.multiline) RoomsLook.fitSize(_bannerHint, 11);
            }
        }

        // LEAVE in the room: the only way out of it (the cross only hides
        // the window).
        protected function onLeave(e:Event):void
        {
            if (win._view == "room" && win._room != null)
                win.ask(RoomsWire.LEAVE, 1);
        }

        // Into the room's match now, without waiting for the countdown.
        protected function onJoinMatch(e:Event):void
        {
            if (win._steps.length > 0)
                return;
            win.busy(e);
            win.ask(RoomsWire.JOIN_MATCH, 1);
            win._fastUntil = getTimer() + 5000;
        }

        // A private room's owner starts its match now, with whoever is in.
        protected function onStart(e:Event):void
        {
            if (win._steps.length > 0 || !startsByOwner())
                return;
            win.busy(e);
            win.ask(RoomsWire.START, 1);
            win._fastUntil = getTimer() + 5000;
        }

        // The room offered of a lower max level: joining it leaves ours.
        protected function onSwitch(e:Event):void
        {
            var to:Object = e.currentTarget.data;
            if (to == null || win._steps.length > 0)
                return;
            win.busy(e);
            win._code = RoomCode.NONE;
            win.ask(RoomsWire.JOIN + to.key, 1);
            win._fastUntil = getTimer() + 5000;
        }

        protected function onVote(e:MouseEvent):void
        {
            castVote(e.currentTarget as DisplayObject, e);
        }

        protected function castVote(control:DisplayObject, e:MouseEvent):void
        {
            RoomsLook.clickSound();
            win.ask(RoomsWire.VOTE + int(control.name), 1);
        }

        protected function onKick(e:Event):void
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
