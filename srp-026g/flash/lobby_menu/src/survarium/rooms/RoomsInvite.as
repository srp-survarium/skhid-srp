package survarium.rooms
{
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import survarium.constants.RoomKind;
    import survarium.controls.Modals;
    import survarium.data.LocalizationData;

    // Invitations into a mission's room (rooms.md, "Invitations"), popups over the window in the
    // offer popup's look: whom we may invite (opened from a free seat), and an invitation to us, with
    // Accept and Decline, which the server's state tells (`V` row) until it ends.
    public class RoomsInvite
    {
        private static const W:Number = 460;
        private static const HEAD:Number = 44;
        private static const ROW_H:int = 34;
        private static const FOOT:Number = 54;
        private static const BUTTON_W:Number = 160;
        private static const CHIP_W:Number = 110;

        private var win:RoomsWindow;
        private var look:RoomsLook;
        // The invitation to us: {number, map, name, ends (the game's clock, ms)}; null: none.
        internal var _invitation:Object = null;
        // Whom we may invite, {account, invited, name}; null: that popup is shut.
        internal var _invitees:Array = null;

        public function RoomsInvite(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        // A state's rows: its `V` row (`V;<number>;<secs>;<map>;<name>`) or none. True when the
        // popup changed: a new invitation, or ours gone.
        internal function takeState(rows:Array):Boolean
        {
            for (var k:int = 1; k < rows.length; k++)
            {
                var f:Array = RoomsWire.fields(rows[k]);
                if (f[0] != "V")
                    continue;
                var fresh:Boolean = _invitation == null || _invitation.number != int(f[1]);
                _invitation = {"number": int(f[1]), "ends": getTimer() + 1000 * int(f[2]), "map": int(f[3]),
                    "name": f.slice(4).join(";")};
                if (fresh)
                {
                    win.wantMissions(RoomKind.MISSION);
                    modal();
                }
                return fresh;
            }
            var had:Boolean = _invitation != null;
            _invitation = null;
            return had;
        }

        // Esc is the popup's while one is up: it declines, or shuts the list.
        private function modal():void
        {
            Modals.open(this, Modals.LOBBY, function():void
            {
                if (_invitation != null)
                    answer(RoomsWire.DECLINE);
                else if (_invitees != null)
                    onShut(null);
            }, function():Boolean
            {
                return (_invitation != null || _invitees != null) && win._shown && !win.resultsUp();
            });
        }

        // `S1;H;<count>` and a `H;<account>;<invited>;<name>` row each.
        internal function takeInvitees(rows:Array):void
        {
            if (_invitees == null)
                return;
            _invitees = [];
            for (var k:int = 1; k < rows.length; k++)
            {
                var f:Array = RoomsWire.fields(rows[k]);
                if (f[0] == "H")
                    _invitees.push({"account": uint(f[1]), "invited": f[2] == "1", "name": f.slice(3).join(";")});
            }
        }

        // The invite list, asked of the server and shown.
        internal function open():void
        {
            _invitees = [];
            win.ask(RoomsWire.INVITEES, 1);
            win.render();
            modal();
        }

        // Once a second: an invitation that ran out is gone. True when it was.
        internal function ended():Boolean
        {
            if (_invitation == null || getTimer() < _invitation.ends)
                return false;
            _invitation = null;
            return true;
        }

        internal function render():void
        {
            if (_invitation != null)
                invitation();
            else if (_invitees != null && win._room != null && RoomKind.hasMission(win._room.kind))
                invitees();
        }

        private function invitation():void
        {
            var y:Number = frame(HEAD + 2 * ROW_H + FOOT, "st_srp_rooms_invitation");
            var x:Number = int((look._w - W) / 2);
            look.rowText(look._content, LocalizationData.format("st_srp_rooms_invites_you", _invitation.name), x + 20,
                y + HEAD + ROW_H / 2, W - 40, 16, RoomsLook.LIGHT, "center", 11);
            var mission:Object = win.mission(_invitation.map);
            var entry:Object = win.entry(_invitation.map);
            var what:String = mission != null ? mission.title : "";
            if (entry != null)
                what += (what != "" ? "  ·  " : "") + win.levelName(entry.level);
            look.rowText(look._content, what, x + 20, y + HEAD + ROW_H + ROW_H / 2, W - 40, 16, RoomsLook.GOLD, "center", 11);
            var by:Number = y + HEAD + 2 * ROW_H + (FOOT - 32) / 2;
            look.button(look._content, win.say("st_srp_rooms_decline"), x + W / 2 - BUTTON_W - 8, by, BUTTON_W, onDecline, null, 32);
            look.button(look._content, win.say("st_srp_rooms_accept"), x + W / 2 + 8, by, BUTTON_W, onAccept, null, 32, true);
        }

        private function invitees():void
        {
            var rows:int = Math.max(1, _invitees.length);
            var y:Number = frame(HEAD + rows * ROW_H + FOOT, "st_srp_rooms_invite");
            var x:Number = int((look._w - W) / 2);
            if (_invitees.length == 0)
                look.rowText(look._content, win.say("st_srp_rooms_nobody_to_invite"), x + 20, y + HEAD + ROW_H / 2, W - 40, 15,
                    RoomsLook.GREY, "center", 11);
            for (var i:int = 0; i < _invitees.length; i++)
            {
                var each:Object = _invitees[i];
                var middle:Number = y + HEAD + i * ROW_H + ROW_H / 2;
                var name:TextField = look.rowText(look._content, "", x + 24, middle, W - CHIP_W - 56, 16, RoomsLook.LIGHT);
                RoomsLook.fitName(name, each.name, "");
                var word:String = win.say(each.invited ? "st_srp_rooms_invited" : "st_srp_rooms_invite");
                var chip:Sprite = chipAt(x + W - 20 - CHIP_W, middle, CHIP_W, word, !each.invited);
                chip.name = "invite:" + i;
                if (!each.invited)
                    look.presses.add(chip, onInvite);
                look._content.addChild(chip);
            }
            look.button(look._content, win.say("st_srp_rooms_back"), x + (W - BUTTON_W) / 2,
                y + HEAD + rows * ROW_H + (FOOT - 32) / 2, BUTTON_W, onShut, null, 32);
        }

        // The window dimmed, a box of `h` in its middle with its head; the box's top.
        private function frame(h:Number, title:String):Number
        {
            look.presses.clear();
            var cover:Sprite = new Sprite();
            cover.graphics.beginFill(0x000000, 0.6);
            cover.graphics.drawRect(0, 0, look._w, look._h);
            cover.graphics.endFill();
            look._content.addChild(cover);
            var x:Number = int((look._w - W) / 2);
            var y:Number = int((look._h - h) / 2);
            var box:Shape = new Shape();
            box.graphics.beginFill(0x3A3E44, 1);
            box.graphics.drawRect(x, y, W, h);
            box.graphics.endFill();
            box.graphics.beginFill(0x131517, 1);
            box.graphics.drawRect(x + 1, y + 1, W - 2, h - 2);
            box.graphics.endFill();
            look._content.addChild(box);
            look.rowText(look._content, win.say(title).toUpperCase(), x + 20, y + HEAD / 2, W - 40, 14, RoomsLook.GREY, "center");
            return y;
        }

        // A small framed button with a gold word, as the approved picture's.
        internal function chipAt(x:Number, middle:Number, w:Number, word:String, on:Boolean):Sprite
        {
            var chip:Sprite = new Sprite();
            chip.x = x;
            chip.y = middle - 12;
            chip.graphics.lineStyle(1, 0x3A3E44);
            chip.graphics.beginFill(0x131517, 0.9);
            chip.graphics.drawRect(0, 0, w, 24);
            chip.graphics.endFill();
            look.rowText(chip, word, 4, 12, w - 8, 14, on ? RoomsLook.GOLD : RoomsLook.DIM, "center", 10);
            return chip;
        }

        private function onInvite(chip:Sprite):void
        {
            var each:Object = _invitees != null ? _invitees[int(chip.name.split(":")[1])] : null;
            if (each == null)
                return;
            RoomsLook.clickSound();
            RoomsWire.sendText(RoomsWire.inviteText(each.account));
        }

        private function onShut(e:Event):void
        {
            _invitees = null;
            win.render();
        }

        private function onAccept(e:Event):void
        {
            answer(RoomsWire.ACCEPT);
        }

        private function onDecline(e:Event):void
        {
            answer(RoomsWire.DECLINE);
        }

        // The invitation answered; the server answers with our state.
        internal function answer(base:int):void
        {
            if (_invitation == null)
                return;
            win.ask(base + _invitation.number, 1);
            win._fastUntil = getTimer() + 5000;
            _invitation = null;
            win.render();
        }
    }
}
