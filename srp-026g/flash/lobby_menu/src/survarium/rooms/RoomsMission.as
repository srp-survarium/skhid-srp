package survarium.rooms
{
    import flash.display.GradientType;
    import flash.display.Loader;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.text.TextField;
    import survarium.Picture;
    import survarium.constants.RoomPhase;
    import survarium.data.LocalizationData;

    // A mission's room below its banner (rooms.md, "Mission rooms"): over its map darkened, the
    // mission's card at the left (title, map, time, players, story) and its difficulties, the
    // owner's to choose while the room waits; at the right its players, a row each seat
    // (RoomsRoom.memberRow). No vote, no teams.
    public class RoomsMission
    {
        private static const CARD_X:Number = 44;
        private static const CARD_W:Number = 372;
        // Down from the banner: the card's caption, title, facts and story, and the difficulties
        // (lower when the story is long).
        private static const CAPTION:Number = 33;
        private static const TITLE:Number = 65;
        private static const FACTS:Number = 97;
        private static const STORY:Number = 119;
        private static const CHIPS:Number = 193;
        private static const CHIP_W:Number = 132;
        private static const CHIP_H:int = 36;
        // The players' column, from the window's right edge, and its rows.
        private static const PLAYERS_W:Number = 340;
        private static const PLAYERS_RIGHT:Number = 47;
        private static const ROWS:Number = 47;
        private static const ROW_H:int = 33;
        private static const INVITE_W:Number = 84;
        // The difficulties that have a word; any other shows its name.
        private static const DIFFICULTIES:Array = ["easy", "normal", "hard"];

        private var win:RoomsWindow;
        private var look:RoomsLook;
        private var _picClass:Class = null;
        private var _picLoader:Loader = null;

        public function RoomsMission(win:RoomsWindow)
        {
            super();
            this.win = win;
            look = win.look;
        }

        internal function releaseBackdrop():void
        {
            if (_picLoader != null)
            {
                if (_picLoader.parent != null)
                    _picLoader.parent.removeChild(_picLoader);
                _picLoader.unloadAndStop();
                _picLoader = null;
            }
            _picClass = null;
        }

        internal function render(room:Object, top:Number):void
        {
            var map:int = win.missionMap(room);
            var entry:Object = win.entry(map);
            backdrop(entry, top);
            card(room, win.mission(map), entry, top);
            players(room, top);
        }

        private function backdrop(entry:Object, top:Number):void
        {
            var w:int = look._w - 2;
            var h:int = look._h - RoomsLook.FOOT_H - top;
            var pic:Class = entry != null ? MapPictures.picture(entry.level, entry.weather) : null;
            var pw:int = pic != null ? int(Object(pic).WIDTH) : 0;
            var ph:int = pic != null ? int(Object(pic).HEIGHT) : 0;
            if (pic != null && pw > 0 && ph > 0)
            {
                if (pic != _picClass || _picLoader == null)
                {
                    releaseBackdrop();
                    _picClass = pic;
                    _picLoader = Picture.shown(pic);
                }
                var holder:Sprite = new Sprite();
                holder.x = 1;
                holder.y = top;
                holder.mouseEnabled = false;
                holder.mouseChildren = false;
                var clip:Shape = new Shape();
                clip.graphics.beginFill(0x05080B, 1);
                clip.graphics.drawRect(0, 0, w, h);
                clip.graphics.endFill();
                holder.addChild(clip);
                holder.mask = clip;
                var scale:Number = Math.max(w / pw, h / ph);
                _picLoader.scaleX = scale;
                _picLoader.scaleY = scale;
                _picLoader.x = (w - pw * scale) / 2;
                _picLoader.y = (h - ph * scale) / 2;
                holder.addChild(_picLoader);
                look._content.addChild(holder);
            }
            else
            {
                releaseBackdrop();
                if (entry != null)
                {
                    var picture:* = look.mapRender(entry.level, entry.weather, w, h);
                    picture.x = 1;
                    picture.y = top;
                    look._content.addChild(picture);
                }
            }
            // Darker under the card than under the players: one gradient over both, each column on
            // ground of its own (the card's rows are not the players').
            var across:Matrix = new Matrix();
            across.createGradientBox(w, h);
            var split:int = playersX() - 20;
            for each (var part:Array in [[0, split], [split, w - split]])
            {
                var shade:Shape = new Shape();
                shade.graphics.beginGradientFill(GradientType.LINEAR, [0x05080B, 0x05080B], [0.84, 0.45], [60, 200], across);
                shade.graphics.drawRect(part[0], 0, part[1], h);
                shade.graphics.endFill();
                shade.x = 1;
                shade.y = top;
                look._content.addChild(shade);
            }
        }

        private function playersX():Number
        {
            return look._w - PLAYERS_RIGHT - PLAYERS_W;
        }

        private function card(room:Object, mission:Object, entry:Object, top:Number):void
        {
            look.rowText(look._content, win.say("st_srp_rooms_mission").toUpperCase(), CARD_X, top + CAPTION, CARD_W, 13, RoomsLook.GREY);
            // Its words are asked for and drawn when they come (RoomsWindow.take).
            if (mission == null)
                return;
            var title:TextField = look.rowText(look._content, mission.title, CARD_X, top + TITLE, CARD_W, 30, 0xFFFFFF, "left", 20);
            RoomsLook.fitName(title, mission.title, "");
            var facts:Array = entry != null ? [win.levelName(entry.level)] : [];
            facts.push(LocalizationData.format("st_srp_rooms_mission_time", mission.minutes),
                mission.least == mission.most ? LocalizationData.format("st_srp_pvb_players", mission.most)
                    : LocalizationData.format("st_srp_rooms_mission_players", mission.least, mission.most));
            look.rowText(look._content, facts.join("  ·  "), CARD_X, top + FACTS, CARD_W, 14, RoomsLook.GREY, "left", 10);
            var story:TextField = look.text(look._content, "", CARD_X, top + STORY, CARD_W, 18, RoomsLook.LIGHT);
            story.multiline = true;
            story.wordWrap = true;
            story.text = mission.about;
            story.height = story.textHeight + 6;
            difficulties(room, mission.levels, Math.max(top + CHIPS, story.y + story.height + 16));
        }

        private function difficulties(room:Object, levels:Array, y:Number):void
        {
            var choose:Boolean = room.owner && room.phase == RoomPhase.WAITING;
            var w:Number = Math.min(CHIP_W, int(CARD_W / levels.length));
            for (var i:int = 0; i < levels.length; i++)
            {
                var on:Boolean = i == room.difficulty;
                var chip:Sprite = new Sprite();
                chip.x = CARD_X + i * w;
                chip.y = y;
                chip.graphics.beginFill(on ? 0x3C2C10 : 0x000000, on ? 0.9 : 0.45);
                chip.graphics.drawRect(0, 0, w, CHIP_H);
                chip.graphics.endFill();
                if (on)
                {
                    chip.graphics.beginFill(RoomsLook.GOLD, 1);
                    chip.graphics.drawRect(0, CHIP_H - 3, w, 3);
                    chip.graphics.endFill();
                }
                var name:String = DIFFICULTIES.indexOf(levels[i]) >= 0 ? win.say("st_srp_rooms_mission_" + levels[i]) : levels[i];
                look.rowText(chip, name, 4, CHIP_H / 2, w - 8, 14, on ? 0xFFFFFF : RoomsLook.GREY, "center", 10);
                chip.name = "difficulty:" + i;
                if (choose && !on)
                    look.presses.add(chip, onDifficulty);
                look._content.addChild(chip);
            }
        }

        private function onDifficulty(chip:Sprite):void
        {
            if (win._room == null || win._steps.length > 0)
                return;
            RoomsLook.clickSound();
            win.ask(RoomsWire.LEVEL + int(chip.name.split(":")[1]), 1);
        }

        private function players(room:Object, top:Number):void
        {
            var x:Number = playersX();
            look.rowText(look._content, win.say("st_srp_rooms_players").toUpperCase(), x, top + CAPTION, PLAYERS_W, 13, RoomsLook.GREY);
            look.line(look._content, x, top + ROWS - 1, PLAYERS_W);
            var rows:Sprite = new Sprite();
            rows.x = x;
            rows.y = top + ROWS;
            look._content.addChild(rows);
            var seats:int = Math.max(room.size, room.members.length);
            for (var s:int = 0; s < seats; s++)
                win.roomView.memberRow(rows, room, s, 0, s * ROW_H, PLAYERS_W + 10, ROW_H, null);
            // The first free seat invites (RoomsInvite), while the room waits.
            if (room.phase == RoomPhase.WAITING && room.members.length < room.size)
            {
                var chip:Sprite = win.inviteView.chipAt(x + PLAYERS_W - INVITE_W,
                    top + ROWS + room.members.length * ROW_H + int(ROW_H / 2), INVITE_W, win.say("st_srp_rooms_invite"), true);
                chip.name = "inviteSeat";
                look.presses.add(chip, onInviteSeat);
                look._content.addChild(chip);
            }
        }

        private function onInviteSeat(chip:Sprite):void
        {
            RoomsLook.clickSound();
            win.inviteView.open();
        }
    }
}
