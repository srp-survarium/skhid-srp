package survarium.rooms
{
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.utils.getTimer;
    import scaleform.gfx.FocusManager;
    import scaleform.gfx.MouseEventEx;
    import flash.ui.Keyboard;
    import survarium.constants.RoomCode;
    import survarium.constants.RoomKind;
    import survarium.player.LocalPlayerProfile;

    // Selection, keyboard navigation, queueing and joining are shared by
    // both lobbies. Each lobby owns its layout and member roster.
    public class RoomDirectory
    {
        protected var win:RoomsWindow;
        protected var look:RoomsSkin;
        internal var _selKey:int = 0;
        // The last row pressed, and when: a second press on it soon joins.
        private var _rowKey:int = 0;
        private var _rowAt:int = 0;
        // Its rows' state cells by room key (and the side panel's), so the
        // times change in place.
        internal var _stateCells:Object = {};
        // A right-click on a member of the side panel: the game's
        // right-click menu with "Show player's information", and its window
        // with the member's kits (LobbyMenu.showPlayerInfoMenu, the
        // player-gear feature); the request names the member by its account
        // (`S1;G`).
        internal var _listHits:Array = [];
        internal var _membersBox:Sprite = null;
        // The PIN field of a room with one, and what was typed in it, kept
        // across redraws.
        internal var _joinPin:TextField;
        internal var _pinText:String = "";
        // The friend's room whose PIN is asked (0: none), and when: its field
        // takes the keys once drawn in the next seconds (the list asked for
        // comes then).
        private var _pinFor:int = 0;
        private var _pinForAt:int = 0;

        public function RoomDirectory(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        // Preserve a friend's requested selection until its list arrives.
        // Otherwise fall back to the first room if our choice disappeared.
        internal function selectAvailable():void
        {
            if (_pinFor && _selKey == _pinFor && getTimer() - _pinForAt <= 3000) return;
            if (win._rooms.length && !chosenRoom()) _selKey = win._rooms[0].key;
        }

        protected function notice(y:Number, x:Number, width:Number):void
        {
            if (win._code != RoomCode.NONE)
            {
                var before:int = look._content.numChildren;
                win.message(y);
                if (look._content.numChildren > before)
                {
                    var note:TextField = look._content.getChildAt(before) as TextField;
                    note.x = x;
                    note.width = width;
                    RoomsLook.fitSize(note,12);
                }
            }
            else if (win._queueKey != 0)
            {
                // Waiting in a full room's queue: our place and its name.
                var queued:String = "";
                for (var qi:int = 0; qi < win._rooms.length; qi++)
                    if (win._rooms[qi].key == win._queueKey)
                        queued = " · " + win._rooms[qi].name;
                look.text(look._content, win.say("st_srp_rooms_in_queue") + ": " + win._queuePlace + queued, x, y, width, 16, RoomsLook.GOLD);
            }
        }

        protected function attachRow(inner:Sprite, row:Sprite, room:Object):void
        {
            row.buttonMode = true;
            row.mouseChildren = false;
            row.name = String(room.key);
            row.addEventListener(MouseEvent.CLICK, onRow, false, 0, true);
            inner.addChild(row);
            // A press the content got itself (as on the left side) picks
            // the row too; only where the list shows it (not scrolled away
            // under its mask).
            look.route(row, function(control:DisplayObject, e:MouseEvent):void
            {
                var shown:DisplayObject = (control.parent as Sprite).mask;
                if (shown != null && !shown.hitTestPoint(e.stageX, e.stageY, false))
                    return;
                pickRow(int(control.name));
            });
        }

        protected function actions():void
        {
            var joinable:Object = null;
            for (var j:int = 0; j < win._rooms.length; j++)
                if (win._rooms[j].key == _selKey)
                    joinable = win._rooms[j];
            // A member queues for no room (from no room only): Join, off for
            // a full room and for its own.
            var queuedHere:Boolean = queuedFor(joinable);
            var joinWord:String = queuedHere ? win.say("st_srp_rooms_leave_queue")
                : joinable != null && (joinable.rosterFull || joinable.players >= joinable.size * 2) && win._room == null
                    ? win.say("st_srp_rooms_queue") : win.say("st_srp_rooms_join");
            var made:Array = look.footer(joinable != null ? [[win.say("st_srp_rooms_new"), win.createView.onNew, null], [joinWord, onJoin, joinable]]
                : [[win.say("st_srp_rooms_new"), win.createView.onNew, null]]);
            made[0].name = "roomNew";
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

        private function onRow(e:Event):void
        {
            // The left button only: two right-clicks are no join.
            var ex:MouseEventEx = e as MouseEventEx;
            if (ex != null && ex.buttonIdx != MouseEventEx.LEFT_BUTTON)
                return;
            pickRow(int(e.currentTarget.name));
        }

        // A row pressed: chosen; pressed again within 450 ms, joined (as
        // Join, Queue for a full room).
        private function pickRow(key:int):void
        {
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

        // In the list: Enter joins the room chosen, Up and Down choose the
        // one above or below (scrolled into view). Not while something is
        // typed in another text field (a chat message); the PIN's is ours.
        internal function onKey(e:KeyboardEvent):void
        {
            try
            {
                if (!win._shown || win._view != "list" || win._offer != null || (e.keyCode != Keyboard.ENTER && e.keyCode != Keyboard.UP && e.keyCode != Keyboard.DOWN)
                    || win.resultsUp())
                    return;
                var focus:TextField = win.stage != null ? win.stage.focus as TextField : null;
                if (focus != null && focus != _joinPin && focus.text.length > 0)
                    return;
                if (e.keyCode == Keyboard.ENTER)
                {
                    joinRoom(chosenRoom());
                    return;
                }
                var at:int = -1;
                for (var i:int = 0; i < win._rooms.length; i++)
                    if (win._rooms[i].key == _selKey)
                        at = i;
                var next:int = Math.max(0, Math.min(win._rooms.length - 1, at + (e.keyCode == Keyboard.DOWN ? 1 : -1)));
                if (win._rooms.length == 0 || next == at)
                    return;
                _selKey = win._rooms[next].key;
                // Its row in the scrolled box's view.
                var top:Number = next * RoomsSkin.LIST_ROW;
                if (top < look._scrollPx)
                    look._scrollPx = top;
                else if (top + RoomsSkin.LIST_ROW > look._scrollPx + look._scrollViewH)
                    look._scrollPx = top + RoomsSkin.LIST_ROW - look._scrollViewH;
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
            return win._room == null || (room.key != win._room.key && !room.rosterFull && room.players < room.size * 2);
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
            var start:int = room.rosterFull || room.players >= room.size * 2 ? RoomsWire.QUEUE : RoomsWire.JOIN;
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
        protected function pinAsked(room:Object):void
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
